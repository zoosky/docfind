use serde::{Deserialize, Serialize};

#[cfg(any(feature = "cli", feature = "wasm", feature = "native", test))]
use std::collections::HashMap;

/// A minimal FSST-compressed vector of UTF-8 strings with random access.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FsstStrVec {
	// FSST dictionary we trained (as raw bytes for compact serde)
	dict_syms: Vec<[u8; 8]>,
	dict_lens: Vec<u8>,
	// Concatenated compressed payload and per-item offsets
	offsets: Vec<u32>, // offsets[i] = start of item i in `data`
	data: Vec<u8>,
}

impl FsstStrVec {
	/// Train FSST on `strings` and build the compressed vector.
	#[cfg(any(feature = "cli", test))]
	fn from_strings(strings: &[impl AsRef<str>]) -> Self {
		// 1) Train a compressor on the corpus.
		let sample: Vec<&[u8]> = strings.iter().map(|s| s.as_ref().as_bytes()).collect();
		let compressor = fsst::Compressor::train(&sample);

		// Keep dictionary for later decoding.
		let syms: Vec<fsst::Symbol> = compressor.symbol_table().to_vec();
		let lens: Vec<u8> = compressor.symbol_lengths().to_vec();

		// 2) Compress each string independently; store offsets + bytes.
		let mut offsets = Vec::with_capacity(strings.len());
		let mut data = Vec::new();
		for s in strings {
			offsets.push(data.len() as u32);
			let c = compressor.compress(s.as_ref().as_bytes());
			data.extend_from_slice(&c);
		}

		// 3) Store symbol table as raw bytes for compact serialization.
		let dict_syms: Vec<[u8; 8]> = syms
			.into_iter()
			.map(|sym| u64::to_le_bytes(sym.to_u64()))
			.collect();

		Self {
			dict_syms,
			dict_lens: lens,
			offsets,
			data,
		}
	}

	/// Number of strings
	pub fn len(&self) -> usize {
		self.offsets.len()
	}

	/// Random access: decode item i into an owned String.
	pub fn get(&self, i: usize) -> Option<String> {
		if i >= self.len() {
			return None;
		}
		let start = self.offsets[i] as usize;
		let end = if i + 1 < self.len() {
			self.offsets[i + 1] as usize
		} else {
			self.data.len()
		};
		let codes = &self.data[start..end];

		// Rebuild a Decompressor on-demand. (You can cache this in the struct if you
		// read frequently; it's cheap either way.)
		let syms: Vec<fsst::Symbol> = self
			.dict_syms
			.iter()
			.map(fsst::Symbol::from_slice)
			.collect();
		let decomp = fsst::Decompressor::new(&syms, &self.dict_lens);

		let bytes = decomp.decompress(codes);
		Some(String::from_utf8(bytes).expect("FSST preserves UTF-8 for UTF-8 input"))
	}
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
	pub title: String,
	pub category: String,
	pub href: String,
	pub body: String,
	pub keywords: Option<Vec<String>>,
	/// Language of this document, as in `IndexConfig::language`, for a site
	/// that mixes languages. `None` or an empty string uses the index's
	/// language.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub language: Option<String>,
}

/// Where a document holds a keyword.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
	/// Only in the body.
	Body,
	/// In the title.
	Title,
	/// In the explicit keywords of the document.
	Explicit,
}

/// One entry of a keyword: a document that holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Posting {
	/// The position of the document in the index.
	document: usize,
	/// The score of the keyword in the document: 100 for an explicit
	/// keyword, 90 for a title word, and the RAKE score for a body keyword.
	stored: u8,
	/// The number of times the body holds the keyword, times 4, plus the
	/// place: 0 body, 1 title, 2 explicit keyword. One number, so that an
	/// entry stays small: a count below 32 has one byte.
	occurrences: u32,
}

impl Posting {
	/// The largest count that an entry holds.
	const MAX_COUNT: u32 = (1 << 30) - 1;

	/// An entry for the document at the position `document`.
	pub fn new(document: usize, stored: u8, count: u32, place: Place) -> Self {
		let place = match place {
			Place::Body => 0,
			Place::Title => 1,
			Place::Explicit => 2,
		};
		Self {
			document,
			stored,
			occurrences: (count.min(Self::MAX_COUNT) << 2) | place,
		}
	}

	/// The number of times the body of the document holds the keyword.
	pub fn count(&self) -> u32 {
		self.occurrences >> 2
	}

	/// The best place of the keyword in the document.
	pub fn place(&self) -> Place {
		match self.occurrences & 3 {
			0 => Place::Body,
			1 => Place::Title,
			_ => Place::Explicit,
		}
	}
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Index {
	/// FST vector for keyword to entry index
	fst: Vec<u8>,

	/// FSST string vector of all document strings
	document_strings: FsstStrVec,

	/// Vector of keyword to document index entries
	keyword_to_documents: Vec<Vec<Posting>>,

	/// The number of words in the body of each document.
	document_lengths: Vec<u32>,
}

/// The first number of the bytes of an index: a mark and the version of
/// the format, which is 2.
///
/// The first format had no mark. Its bytes started with the length of the
/// keyword map. A decoder of that format reads this number as a length
/// that no file has, and stops. This decoder reads the length of an old
/// index as a wrong mark, and stops. So neither reads the bytes of the
/// other as an index.
const FORMAT: u64 = 0xFFFF_FFFF_FFFF_0002;

impl Index {
	/// Read an index from the bytes of [`Index::to_bytes`].
	///
	/// Bytes in another format are an error: build the index again with the
	/// version of this library that reads it.
	pub fn from_bytes(bytes: &[u8]) -> Result<Self, Box<dyn std::error::Error>> {
		let (format, rest) =
			postcard::take_from_bytes::<u64>(bytes).map_err(|_| "the bytes are not a search index")?;
		if format != FORMAT {
			return Err("the search index has another format: build it again with this version".into());
		}
		let index: Index = postcard::from_bytes(rest)?;
		if index.document_lengths.len() != index.document_strings.len() / 4 {
			return Err("the search index is damaged: it has no length for each document".into());
		}
		Ok(index)
	}

	pub fn to_bytes(&self) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
		let bytes = postcard::to_extend(&FORMAT, Vec::new())?;
		Ok(postcard::to_extend(self, bytes)?)
	}

	/// The number of documents.
	pub fn document_count(&self) -> usize {
		self.document_lengths.len()
	}

	/// The number of different keywords.
	pub fn keyword_count(&self) -> usize {
		self.keyword_to_documents.len()
	}
}

/// Configuration for keyword extraction during index building.
#[cfg(any(feature = "cli", test))]
#[derive(Debug, Clone)]
pub struct IndexConfig {
	/// Maximum single-word keywords to extract from each document body via RAKE.
	/// Default: 20. Higher values improve recall for large documents but increase
	/// index size.
	pub single_word_budget: usize,
	/// Maximum two-word keywords to extract from each document body via RAKE.
	/// Default: 10. Higher values improve recall for multi-word phrases.
	pub multi_word_budget: usize,
	/// Language of the documents, which picks the stop words that split a body
	/// into keyword candidates and that title words skip: a tag whose primary
	/// subtag is `de` (`de`, `de-CH`) for German, anything else for English.
	/// A document's own [`Document::language`] wins. Default: `"en"`. A stop
	/// list of the wrong language splits nothing, so a German body under the
	/// English list came back as one candidate per clause, too long to keep.
	pub language: String,
	/// Each word of a body is a keyword, not only the words that the two
	/// budgets keep. Stop words and words of one character stay out.
	/// Default: `false`.
	///
	/// A search then finds a word that a page holds one time, at the cost
	/// of a larger index. Use it with [`Ranking::Bm25`]: the stored score
	/// of such a word is 1, and only the count tells a main word from a
	/// word in passing.
	pub full_text: bool,
	/// With `full_text`: the parts of a word that a full stop, a slash, or
	/// another mark divides are keywords too. A search for `state_file`
	/// then finds `auth.session.state_file`, and a search for a file name
	/// finds its path. `_` and `-` do not divide a word. Default: `false`.
	pub split_names: bool,
}

#[cfg(any(feature = "cli", test))]
impl Default for IndexConfig {
	fn default() -> Self {
		Self {
			single_word_budget: 20,
			multi_word_budget: 10,
			language: "en".to_string(),
			full_text: false,
			split_names: false,
		}
	}
}

/// Characters that end a clause at the edge of a token. Inside a token they
/// are part of the word, as the query side keeps them: `CI/CD`, `user(s)`
/// and a URL stay whole.
#[cfg(any(feature = "cli", test))]
const CLAUSE_MARKS: &[char] = &[
	';', '!', '?', '(', ')', '[', ']', '{', '}', '"', '“', '”', '„', '‘', '‚', '«', '»', '‹', '›',
	'–', '—', '…', '|', '•',
];

/// Characters stripped from the ends of a word: quotes and the markup a
/// stripped markdown body keeps. Not `+` or `#`, so `C++` and `C#` stay whole.
#[cfg(any(feature = "cli", test))]
const WORD_EDGES: &[char] = &['\'', '’', '`', '*', '_', '~', '>'];

/// Whether a token's last character is a closing bracket the token opened,
/// so it belongs to the word: `user(s)`, `array[0]`.
#[cfg(any(feature = "cli", test))]
fn closes_inside(token: &str, close: char) -> bool {
	let open = match close {
		')' => '(',
		']' => '[',
		'}' => '{',
		_ => return false,
	};
	token[..token.len() - close.len_utf8()].contains(open)
}

/// The clauses of `text`, the fragments RAKE takes keyword candidates from,
/// as their words joined by single spaces.
///
/// A candidate never spans a clause: one ends at a blank line or a paragraph
/// separator, at a [`CLAUSE_MARKS`] character at the edge of a token, after
/// a word that ends in `.`, `,` or `:`, and at a token with no letter or
/// digit, such as a list marker, a heading's `#` or a table's `|`. A single
/// line break is a soft wrap, as in markdown, so where an author wraps a
/// paragraph does not change the index. A single letter with a full stop,
/// as in `z. B.`, ends a clause and is left out, so it never becomes a
/// one-letter keyword; `Dr.`, `U.K.` and `.js` stay words. A full stop
/// inside `node.js` or `1.5`, an apostrophe inside `doesn't` and a hyphen
/// inside `E-Mail` stay part of their word, and a typographic apostrophe is
/// read as `'`, so a contraction still matches its stop word.
#[cfg(any(feature = "cli", test))]
fn clauses(text: &str) -> Vec<String> {
	let mut out = Vec::new();
	let mut clause: Vec<String> = Vec::new();
	let mut flush = |clause: &mut Vec<String>| {
		if !clause.is_empty() {
			out.push(clause.join(" "));
			clause.clear();
		}
	};
	let text = text
		.replace("\r\n", "\n")
		.replace('\r', "\n")
		.replace('\u{2029}', "\n\n");
	for line in text.split('\n') {
		if line.trim().is_empty() {
			flush(&mut clause);
			continue;
		}
		for token in line.split_whitespace() {
			let mut core = token;
			if let Some(stripped) = core.strip_prefix(CLAUSE_MARKS) {
				flush(&mut clause);
				core = stripped.trim_start_matches(CLAUSE_MARKS);
			}
			// Trailing marks and sentence punctuation, in any order: `U.K.).`
			let mut ends_clause = false;
			let mut full_stop = false;
			while let Some(last) = core.chars().last() {
				let mark = CLAUSE_MARKS.contains(&last) && !closes_inside(core, last);
				if !mark && !matches!(last, '.' | ',' | ':') {
					break;
				}
				ends_clause = true;
				full_stop |= last == '.';
				core = &core[..core.len() - last.len_utf8()];
			}
			let word = core
				.trim_matches(WORD_EDGES)
				.trim_end_matches('-')
				.replace('’', "'");
			let letters = word.chars().filter(|c| c.is_alphanumeric()).count();
			let abbreviation = letters == 1 && full_stop && word.chars().all(char::is_alphabetic);
			if letters == 0 || abbreviation {
				flush(&mut clause);
				continue;
			}
			clause.push(word);
			if ends_clause {
				flush(&mut clause);
			}
		}
	}
	flush(&mut clause);
	out
}

/// Whether a language tag selects the German stop list.
#[cfg(any(feature = "cli", test))]
fn is_german(language: &str) -> bool {
	language
		.split(['-', '_'])
		.next()
		.is_some_and(|primary| primary.eq_ignore_ascii_case("de"))
}

/// Where each RAKE candidate of `clauses` first appears, in reading order:
/// RAKE's own split of a clause into phrases at stop words, numbered.
#[cfg(any(feature = "cli", test))]
fn phrase_order(
	clauses: &[String],
	stop_words: &std::collections::HashSet<String>,
) -> HashMap<String, usize> {
	let mut order = HashMap::new();
	for clause in clauses {
		let mut phrase: Vec<&str> = Vec::new();
		for word in clause.split_whitespace().chain(std::iter::once("")) {
			if word.is_empty() || stop_words.contains(&word.to_lowercase()) {
				if !phrase.is_empty() {
					let next = order.len();
					order.entry(phrase.join(" ")).or_insert(next);
					phrase.clear();
				}
			} else {
				phrase.push(word);
			}
		}
	}
	order
}

/// A word as the index counts it: in lower case, and without the marks at
/// its ends.
#[cfg(any(feature = "cli", test))]
fn counted_word(token: &str) -> String {
	token
		.trim_matches(|c: char| !c.is_alphanumeric())
		.to_lowercase()
}

/// The parts of `word` that a slash or another mark divides, without the
/// word itself: `auth`, `session`, and `state_file` for
/// `auth.session.state_file`, and `components.mdx`, `components`, and `mdx`
/// among the parts of a path.
#[cfg(any(feature = "cli", test))]
fn name_parts(word: &str) -> Vec<String> {
	let is_mark = |c: char| !(c.is_alphanumeric() || c == '_' || c == '-');
	let mut parts: Vec<String> = word
		.split('/')
		.chain(word.split(is_mark))
		.map(counted_word)
		.filter(|part| !part.is_empty() && part != word)
		.collect();
	parts.sort();
	parts.dedup();
	parts
}

/// The words of a body, for the counts of its keywords.
#[cfg(any(feature = "cli", test))]
struct BodyWords {
	/// Each word with the number of its clause, in reading order.
	words: Vec<(usize, String)>,
	/// The number of times the body holds each word, and each part of a
	/// name when the index splits names.
	counts: HashMap<String, u32>,
	/// The different words and parts, in the order of their first place.
	order: Vec<String>,
}

#[cfg(any(feature = "cli", test))]
impl BodyWords {
	fn new(fragments: &[String], split_names: bool) -> Self {
		let mut body = Self {
			words: Vec::new(),
			counts: HashMap::new(),
			order: Vec::new(),
		};
		for (clause, fragment) in fragments.iter().enumerate() {
			for token in fragment.split_whitespace() {
				let word = counted_word(token);
				if word.is_empty() {
					continue;
				}
				if split_names {
					for part in name_parts(&word) {
						body.count(part);
					}
				}
				body.count(word.clone());
				body.words.push((clause, word));
			}
		}
		body
	}

	fn count(&mut self, word: String) {
		match self.counts.get_mut(&word) {
			Some(count) => *count = count.saturating_add(1),
			None => {
				self.order.push(word.clone());
				self.counts.insert(word, 1);
			}
		}
	}

	/// The number of words. A part of a name is not a word of its own.
	fn length(&self) -> u32 {
		u32::try_from(self.words.len()).unwrap_or(u32::MAX)
	}

	/// The number of times the body holds `keyword`, which is one word or
	/// two words of one clause.
	fn count_of(&self, keyword: &str) -> u32 {
		let Some((first, second)) = keyword.split_once(' ') else {
			return self.counts.get(keyword).copied().unwrap_or(0);
		};
		let pairs = self
			.words
			.windows(2)
			.filter(|pair| pair[0].0 == pair[1].0 && pair[0].1 == first && pair[1].1 == second)
			.count();
		u32::try_from(pairs).unwrap_or(u32::MAX)
	}
}

/// A keyword of one document.
#[cfg(any(feature = "cli", test))]
struct DocumentKeyword {
	keyword: String,
	/// 100 for an explicit keyword, 90 for a title word, and the RAKE score
	/// for a body keyword.
	score: f64,
	/// The number of times the body holds the keyword.
	count: u32,
	place: Place,
}

/// The keywords of one document with their scores, in the order the index
/// takes them: explicit keywords, then title words, then RAKE's body
/// keywords within the budgets of `config`, and then, in a full-text index,
/// each other word of the body. The second value is the number of words of
/// the body. `german_doc` selects the German stop list, which `german`
/// holds when any document of the index needs it.
#[cfg(any(feature = "cli", test))]
fn document_keywords(
	doc: &Document,
	german_doc: bool,
	config: &IndexConfig,
	english: &std::collections::HashSet<String>,
	english_rake: &rake::Rake,
	german: Option<&(std::collections::HashSet<String>, rake::Rake)>,
) -> (Vec<DocumentKeyword>, u32) {
	use std::collections::HashSet;

	let mut keyword_set: HashSet<String> = HashSet::new();
	let mut keywords: Vec<(String, f64, Place)> = Vec::new();

	let (sw, rake) = match german {
		Some((words, rake)) if german_doc => (words, rake),
		_ => (english, english_rake),
	};

	// Explicit keywords skip the English stop words only, as before
	// languages existed: "MIT" or "Über" on a German page stays.
	if let Some(kw) = &doc.keywords {
		for k in kw {
			let keyword = k
				.trim_matches(|c: char| !c.is_alphanumeric())
				.to_lowercase();
			if !keyword.is_empty() && !english.contains(&keyword) && !keyword_set.contains(&keyword) {
				keywords.push((keyword.clone(), 100.0, Place::Explicit));
				keyword_set.insert(keyword.clone());
			}
		}
	}

	// add keywords from title; a title made only of stop words, such as
	// "Über uns", keeps those of three letters or more, or its page could
	// not be found by name
	let title_words = doc
		.title
		.split_whitespace()
		.map(|w| {
			w.trim_matches(|c: char| !c.is_alphanumeric())
				.to_lowercase()
		})
		.filter(|w| !w.is_empty())
		.collect::<HashSet<String>>(); // deduplicate
	let content_words = title_words
		.iter()
		.filter(|w| !sw.contains(*w))
		.cloned()
		.collect::<HashSet<String>>();
	let title_keywords = if content_words.is_empty() {
		title_words
			.into_iter()
			.filter(|w| w.chars().count() >= 3)
			.collect()
	} else {
		content_words
	};
	let mut title_keywords: Vec<String> = title_keywords.into_iter().collect();
	title_keywords.sort();
	for tk in title_keywords {
		if !keyword_set.contains(&tk) {
			keywords.push((tk.clone(), 90.0, Place::Title));
			keyword_set.insert(tk.clone());
		}
	}

	let fragments = clauses(&doc.body);
	let order = phrase_order(&fragments, sw);
	let mut body_keywords = rake.run_fragments(fragments.iter().map(String::as_str));
	// RAKE collects its candidates in a hash map and sorts by score alone,
	// so keywords of equal score come out in hash order, and the budget
	// below would keep a different subset on every run. Ties are broken by
	// where the keyword first appears in the body, so the subset the budget
	// keeps is the one a reader meets first, the same on every run and on
	// every page, rather than the alphabetically earliest words sitewide;
	// the keyword itself settles the rest. The positions come from the
	// clause scan, once per candidate, so a long page sorts in
	// O(k log k). total_cmp keeps the order total even for a score that
	// is not a number.
	let first_at = |k: &rake::KeywordScore| order.get(&k.keyword).copied().unwrap_or(usize::MAX);
	body_keywords.sort_by(|a, b| {
		b.score
			.total_cmp(&a.score)
			.then_with(|| first_at(a).cmp(&first_at(b)))
			.then_with(|| a.keyword.cmp(&b.keyword))
	});
	let mut single_word_budget = config.single_word_budget;
	let mut double_word_budget = config.multi_word_budget;

	for k in &body_keywords {
		let keyword = k.keyword.to_lowercase();

		// A lone character matches every short query within one edit.
		if keyword.chars().count() < 2 {
			continue;
		}

		// continue if keyword is already in title keywords
		if keyword_set.contains(&keyword) {
			continue;
		}

		let whitespace_count = keyword.matches(' ').count();

		let mut kept = false;
		if whitespace_count == 0 && single_word_budget > 0 {
			single_word_budget -= 1;
			kept = true;
		} else if whitespace_count == 1 && double_word_budget > 0 {
			double_word_budget -= 1;
			kept = true;
		}
		if kept {
			keywords.push((keyword.clone(), k.score, Place::Body));
			keyword_set.insert(keyword.clone());
		}
		// A phrase's words are what a reader searches for: prefix
		// matching finds "stress" in the kept pair "stress steigt" but
		// never "erstgespräch" in "kostenloses erstgespräch", and a
		// clause of three or more content words is too long to keep at
		// all. Each unseen word of two or more characters takes a
		// single-word slot, in clause order, with the clause's score.
		if whitespace_count >= 1 {
			for word in keyword.split(' ') {
				if single_word_budget == 0 {
					break;
				}
				if word.chars().count() < 2 || keyword_set.contains(word) {
					continue;
				}
				single_word_budget -= 1;
				keywords.push((word.to_string(), k.score, Place::Body));
				keyword_set.insert(word.to_string());
			}
		}

		if single_word_budget == 0 && double_word_budget == 0 {
			break;
		}
	}

	let body = BodyWords::new(&fragments, config.full_text && config.split_names);

	// A full-text index: each other word of the body, in reading order,
	// with the lowest score. Its count is what a search ranks it with.
	if config.full_text {
		for word in &body.order {
			if word.chars().count() < 2 || sw.contains(word) || keyword_set.contains(word) {
				continue;
			}
			keywords.push((word.clone(), 1.0, Place::Body));
			keyword_set.insert(word.clone());
		}
	}

	let keywords = keywords
		.into_iter()
		.map(|(keyword, score, place)| DocumentKeyword {
			count: body.count_of(&keyword),
			keyword,
			score,
			place,
		})
		.collect();
	(keywords, body.length())
}

/// Build a search index from the given documents using default keyword budgets.
#[cfg(any(feature = "cli", test))]
pub fn build_index(documents: Vec<Document>) -> Result<Index, Box<dyn std::error::Error>> {
	build_index_with_config(documents, &IndexConfig::default())
}

/// Build a search index from the given documents with custom keyword extraction settings.
///
/// With the `parallel` feature, the keyword extraction runs on the current
/// rayon pool: the global pool, or the pool of an enclosing
/// `ThreadPool::install`, which is how a caller limits the threads.
#[cfg(any(feature = "cli", test))]
pub fn build_index_with_config(
	documents: Vec<Document>,
	config: &IndexConfig,
) -> Result<Index, Box<dyn std::error::Error>> {
	use std::collections::HashSet;

	let stop_list = |list: &str| {
		list
			.lines()
			.filter(|line| !line.is_empty() && !line.starts_with('#'))
			.map(|line| line.to_lowercase())
			.collect::<HashSet<String>>()
	};
	let language_of = |doc: &Document| -> bool {
		is_german(
			doc
				.language
				.as_deref()
				.filter(|language| !language.is_empty())
				.unwrap_or(&config.language),
		)
	};
	let english = stop_list(include_str!("../english.stop"));
	let english_rake = rake::Rake::new(rake::StopWords::from(english.clone()));
	// Only an index with a German document pays for the German list.
	let german = documents.iter().any(|doc| language_of(doc)).then(|| {
		let words = stop_list(include_str!("../german.stop"));
		let rake = rake::Rake::new(rake::StopWords::from(words.clone()));
		(words, rake)
	});

	// Each document's keywords depend on that document alone. With the
	// `parallel` feature they are extracted first, on the caller's current
	// rayon pool, and merged below in document order. Without it, each
	// document is extracted as the merge reaches it, so only one keyword list
	// is held at a time. The merge order is what the index depends on, so the
	// index is the same with and without the feature. The lists the parallel
	// path holds are small: the budgets cap each at about 30 keywords.
	let extract = |doc: &Document| {
		document_keywords(
			doc,
			language_of(doc),
			config,
			&english,
			&english_rake,
			german.as_ref(),
		)
	};
	#[cfg(feature = "parallel")]
	let per_document = {
		use rayon::prelude::*;
		documents
			.par_iter()
			.map(extract)
			.collect::<Vec<(Vec<DocumentKeyword>, u32)>>()
			.into_iter()
	};
	#[cfg(not(feature = "parallel"))]
	let per_document = documents.iter().map(extract);

	let mut strings: Vec<&str> = Vec::new();
	// A keyword entry holds its document's position, not its href: two
	// documents may share an href, and each keeps its own entries.
	let mut keywords_to_documents: HashMap<String, Vec<(f64, Posting)>> = HashMap::new();
	let mut document_lengths: Vec<u32> = Vec::with_capacity(documents.len());

	for (doc_index, (doc, (keywords, length))) in documents.iter().zip(per_document).enumerate() {
		strings.push(&doc.title);
		strings.push(&doc.category);
		strings.push(&doc.href);
		strings.push(&doc.body);
		document_lengths.push(length);

		for keyword in keywords {
			// `as u8` stores 0 for a score that is not a number, and 255
			// for a score above it.
			let posting = Posting::new(doc_index, keyword.score as u8, keyword.count, keyword.place);
			keywords_to_documents
				.entry(keyword.keyword)
				.or_default()
				.push((keyword.score, posting));
		}
	}

	// Keyword count available via the returned Index

	let mut fst_builder = fst::MapBuilder::memory();
	let mut keyword_to_documents: Vec<Vec<Posting>> = Vec::new();
	let mut keywords: Vec<String> = keywords_to_documents.keys().cloned().collect();
	keywords.sort();

	for (index, keyword) in keywords.iter().enumerate() {
		fst_builder.insert(keyword, index as u64)?;

		let mut doc_scores = keywords_to_documents.get(keyword).unwrap().clone();
		// A score that is not a number sorts as 0, the value `as u8` stores
		// for it, so it goes last and never panics the sort.
		let score = |s: f64| if s.is_nan() { 0.0 } else { s };
		doc_scores.sort_by(|a, b| score(b.0).total_cmp(&score(a.0)));

		let entry = doc_scores
			.iter()
			.map(|(_, posting)| *posting)
			.collect::<Vec<Posting>>();

		keyword_to_documents.push(entry);
	}

	let fst = fst_builder.into_inner().unwrap();
	let document_strings = FsstStrVec::from_strings(&strings);

	Ok(Index {
		fst,
		document_strings,
		keyword_to_documents,
		document_lengths,
	})
}

/// A document that a search found, with its score.
#[cfg(any(feature = "wasm", feature = "native", test))]
#[derive(Debug)]
pub struct ScoredDocument {
	pub document: Document,
	/// The relevance of the document for the query. A higher score is a
	/// better match. Compare it only with the scores of the same search: the
	/// weight of a term depends on the index.
	pub score: f32,
	/// The number of terms of the query that the document matched closely:
	/// with an equal keyword, with a keyword that is the term and a short
	/// ending, or, for a term of four or more characters, with a keyword one
	/// edit away. With [`Ranking::MatchedTerms`], the results are in the
	/// order of this number first, and of `score` second, and a weaker
	/// match adds to the score only. With [`Ranking::Bm25`], the score alone
	/// gives the order.
	pub matched_terms: usize,
}

/// The order of the results of a search.
#[cfg(any(feature = "wasm", feature = "native", test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ranking {
	/// The number of closely matched terms first, then a score from the
	/// stored score of each keyword. This order fits an index of the
	/// keywords of each page and a query of a few words, as in a search
	/// box. It is the order of [`search`] and of [`search_scored`].
	#[default]
	MatchedTerms,
	/// A BM25 score, and no other key. The score of a term grows with the
	/// number of times a document holds it, and less so in a long document.
	/// A title word and an explicit keyword count as more occurrences. A
	/// term of few documents counts more than a term of many. This order
	/// fits a full-text index (see `IndexConfig::full_text`) and a query
	/// that is a question in full words.
	Bm25,
}

/// The quality of an exact match of a term and a keyword. The other
/// qualities are parts of it.
#[cfg(any(feature = "wasm", feature = "native", test))]
const EXACT_MATCH: u64 = 1024;

/// The lowest quality of a keyword that starts with the term. A reader
/// who types the start of a word wants that word, so each prefix match is
/// better than each edit match.
#[cfg(any(feature = "wasm", feature = "native", test))]
const PREFIX_MATCH: u64 = 512;

/// The part of the quality of a prefix match that the lengths decide: all
/// of it when the term is almost the keyword, little of it when the keyword
/// is much longer.
#[cfg(any(feature = "wasm", feature = "native", test))]
const PREFIX_LENGTH_SPAN: u64 = 256;

/// The quality of a keyword that is one edit from the term.
#[cfg(any(feature = "wasm", feature = "native", test))]
const EDIT_MATCH: u64 = 448;

/// The shortest term, in characters, that matches a keyword one edit away.
/// A shorter term is one edit from too many keywords: `ms` would match
/// `js`, `m`, and `mss`.
#[cfg(any(feature = "wasm", feature = "native", test))]
const EDIT_MATCH_MIN_CHARS: usize = 3;

/// The shortest term, in characters, for which a prefix match or an edit
/// match can be a close match. A shorter term starts too many keywords:
/// `do` starts `docs`, and `i` starts `index`.
#[cfg(any(feature = "wasm", feature = "native", test))]
const CLOSE_PREFIX_MIN_CHARS: usize = 3;

/// The shortest term, in characters, for which a keyword one edit away is a
/// close match. `how` is one edit from `hot` and from `show`.
#[cfg(any(feature = "wasm", feature = "native", test))]
const CLOSE_EDIT_MIN_CHARS: usize = 4;

/// Whether a keyword of `keyword_len` bytes that starts with a term of
/// `term_len` bytes and `term_chars` characters is a close match: the term
/// is two thirds of the keyword or more. `render` is close to `renders`
/// and not to `rendering`, and `the` is not close to `theme`.
#[cfg(any(feature = "wasm", feature = "native", test))]
fn is_close_prefix(term_len: usize, term_chars: usize, keyword_len: usize) -> bool {
	term_chars >= CLOSE_PREFIX_MIN_CHARS && term_len * 3 >= keyword_len * 2
}

/// The score that a result shows for one unit of the internal sum: an exact
/// match of a keyword with the stored score 1, in an index where each
/// document has that keyword.
#[cfg(any(feature = "wasm", feature = "native", test))]
const SCORE_UNIT: f32 = (EXACT_MATCH * 32 * 256) as f32;

/// The weight of the stored score of a keyword in a document: 32 times its
/// square root. A title word (90) then counts about five times a body
/// keyword of score 4, not twenty times.
#[cfg(any(feature = "wasm", feature = "native", test))]
fn keyword_weight(stored: u8) -> u64 {
	(u64::from(stored.max(1)) * 1024).isqrt()
}

/// The weight of a term that `matching` of `total` documents hold: 256
/// times the fourth root of `total / matching`. A term of few documents
/// tells more about a document than a term of most documents.
///
/// Integers only, as the rest of the score: the order of two results is
/// then the same on each target, the browser included.
#[cfg(any(feature = "wasm", feature = "native", test))]
fn term_weight(total: usize, matching: usize) -> u64 {
	let total = total.max(matching).max(1) as u64;
	let matching = matching.max(1) as u64;
	((total << 32) / matching).isqrt().isqrt()
}

/// The value 1 of a BM25 number. The numbers are integers with 16 binary
/// places, as the rest of the score: the order of two results is then the
/// same on each target, the browser included.
#[cfg(any(feature = "wasm", feature = "native", test))]
const BM25_ONE: u64 = 1 << 16;

/// The value 1 of the length of a document as a part of the mean length.
#[cfg(any(feature = "wasm", feature = "native", test))]
const LENGTH_ONE: u64 = 1024;

/// The occurrences that a title word counts as, more than its count in the
/// body.
#[cfg(any(feature = "wasm", feature = "native", test))]
const BM25_TITLE_OCCURRENCES: u64 = 3;

/// The occurrences that an explicit keyword counts as. The author of a
/// page selected it, so it counts more than a title word.
#[cfg(any(feature = "wasm", feature = "native", test))]
const BM25_EXPLICIT_OCCURRENCES: u64 = 5;

/// A match that is not close counts as one part in this number: a keyword
/// that is much longer than the term, or an edit of a short term. The
/// short words of a question (`do`, `the`) start many keywords. At full
/// value, those matches together count more than one word on the topic.
#[cfg(any(feature = "wasm", feature = "native", test))]
const BM25_WEAK_MATCH_PART: u64 = 4;

/// The largest count that the BM25 formula reads. A larger count changes
/// the result by less than the last binary place.
#[cfg(any(feature = "wasm", feature = "native", test))]
const BM25_MAX_COUNT: u64 = 1 << 20;

/// The length of a document as a part of the mean length of `documents`
/// documents with `total_length` words together, in units of
/// [`LENGTH_ONE`].
#[cfg(any(feature = "wasm", feature = "native", test))]
fn length_ratio(length: u32, total_length: u64, documents: usize) -> u64 {
	// The mean length with 4 binary places, so that a mean of 1.5 words is
	// not 1 word.
	let mean = (total_length.saturating_mul(16) / (documents.max(1) as u64)).max(1);
	u64::from(length) * LENGTH_ONE * 16 / mean
}

/// The BM25 value of a keyword that a document holds `occurrences` times,
/// with `k1 = 1.2` and `b = 0.75`, in units of [`BM25_ONE`]:
///
/// ```text
/// occurrences * (k1 + 1) / (occurrences + k1 * (1 - b + b * ratio))
/// ```
///
/// One occurrence in a document of the mean length gives 1. The value
/// grows with the count and stays below 2.2. A keyword with no occurrence
/// that the index counted is a keyword with marks inside: it gives 1.
#[cfg(any(feature = "wasm", feature = "native", test))]
fn bm25_value(occurrences: u64, ratio: u64) -> u64 {
	if occurrences == 0 {
		return BM25_ONE;
	}
	let count = occurrences.min(BM25_MAX_COUNT) * LENGTH_ONE;
	// k1 * (1 - b + b * ratio) = 3 * (1 + 3 * ratio) / 10
	let length_part = 3 * (LENGTH_ONE + 3 * ratio) / 10;
	// (k1 + 1) = 11 / 5
	count * 11 * BM25_ONE / (5 * (count + length_part))
}

/// The base 2 logarithm of `x`, in units of [`BM25_ONE`]. `x` has 32
/// binary places and is 1 or more.
#[cfg(any(feature = "wasm", feature = "native", test))]
fn log2_fixed(x: u64) -> u64 {
	let x = x.max(1 << 32);
	let zeros = x.leading_zeros();
	let integer = u64::from(31 - zeros);
	// The number without its integer power of two: 1 or more, below 2,
	// with 63 binary places. Each square gives the next binary place.
	let mut rest = x << zeros;
	let mut fraction = 0;
	for _ in 0..16 {
		let square = (u128::from(rest) * u128::from(rest)) >> 63;
		fraction <<= 1;
		if square >> 64 == 0 {
			rest = square as u64;
		} else {
			fraction |= 1;
			rest = (square >> 1) as u64;
		}
	}
	(integer << 16) | fraction
}

/// The BM25 weight of a term that `matching` of `total` documents hold, in
/// units of [`BM25_ONE`]: the logarithm of
/// `1 + (total - matching + 0.5) / (matching + 0.5)`. The base is 2, not e.
/// That changes each weight by the same factor, and no order.
#[cfg(any(feature = "wasm", feature = "native", test))]
fn bm25_term_weight(total: usize, matching: usize) -> u64 {
	let total = (total.max(matching).max(1) as u64).min(1 << 30);
	let matching = (matching.max(1) as u64).min(total);
	log2_fixed(((2 * total + 2) << 32) / (2 * matching + 1)).max(1)
}

/// The score that a result shows for one unit of the BM25 sum: an exact
/// match with the value 1 of a term with the weight 1.
#[cfg(any(feature = "wasm", feature = "native", test))]
const BM25_SCORE_UNIT: f32 = (EXACT_MATCH * BM25_ONE * BM25_ONE) as f32;

/// The terms of a query: each word, in lower case and without the
/// punctuation at its ends, and then the full query, which finds a keyword
/// of two words and a keyword with punctuation, as `c#`.
#[cfg(any(feature = "wasm", feature = "native", test))]
fn query_terms(query: &str) -> Vec<String> {
	let mut terms: Vec<String> = Vec::new();
	let words = query.split_whitespace().map(|word| {
		word
			.trim_matches(|c: char| !c.is_alphanumeric())
			.to_lowercase()
	});
	for term in words.chain(std::iter::once(query.trim().to_lowercase())) {
		if !term.is_empty() && !terms.contains(&term) {
			terms.push(term);
		}
	}
	terms
}

/// Search the index in the order of [`Ranking::MatchedTerms`], and give
/// each result with its score. See [`search_ranked`].
#[cfg(any(feature = "wasm", feature = "native", test))]
pub fn search_scored(
	index: &Index,
	query: &str,
	max_results: usize,
) -> Result<Vec<ScoredDocument>, Box<dyn std::error::Error>> {
	search_ranked(index, query, max_results, Ranking::MatchedTerms)
}

/// Search the index, and give each result with its score.
///
/// A term of the query matches a keyword that is equal to it, that starts
/// with it, or, for a term of three or more characters, that is one edit
/// from it. For each term a document counts its best keyword only, so a
/// term that matches many keywords of a document counts once.
///
/// The best results match the most terms closely (see
/// [`ScoredDocument::matched_terms`]). A question in full words, as "how do
/// I enable hot reload", then finds the pages on `hot` and `reload`: `do`
/// and `i` start many keywords, and those matches are not close. Among the
/// results with the same number, the score decides: an exact match counts
/// more than a prefix, a prefix more than an edit, a title word more than a
/// body keyword, and a rare term more than a frequent one.
///
/// That is the order of [`Ranking::MatchedTerms`]. With [`Ranking::Bm25`],
/// the terms match the keywords in the same way, and a BM25 score alone
/// gives the order. A match that is not close counts for a quarter there,
/// so the page on `hot` and `reload` still comes first.
///
/// The scores are integers until the last step, so two targets give the
/// same order.
#[cfg(any(feature = "wasm", feature = "native", test))]
pub fn search_ranked(
	index: &Index,
	query: &str,
	max_results: usize,
	ranking: Ranking,
) -> Result<Vec<ScoredDocument>, Box<dyn std::error::Error>> {
	use fst::automaton::{Levenshtein, Str};
	use fst::{Automaton, IntoStreamer, Streamer};

	let map = fst::Map::new(&index.fst)?;
	let total_documents = index.document_strings.len() / 4;
	let total_length: u64 = index.document_lengths.iter().map(|l| u64::from(*l)).sum();

	// document -> (terms matched closely, sum of the term contributions)
	let mut documents: HashMap<usize, (usize, u64)> = HashMap::new();

	for term in query_terms(query) {
		let term_chars = term.chars().count();
		// keyword -> (quality of its match with the term, close match)
		let mut matched: HashMap<u64, (u64, bool)> = HashMap::new();

		let mut stream = map
			.search(Str::new(term.as_str()).starts_with())
			.into_stream();
		while let Some((keyword, keyword_index)) = stream.next() {
			let entry = if keyword.len() == term.len() {
				(EXACT_MATCH, true)
			} else {
				(
					PREFIX_MATCH + PREFIX_LENGTH_SPAN * term.len() as u64 / keyword.len() as u64,
					is_close_prefix(term.len(), term_chars, keyword.len()),
				)
			};
			matched.insert(keyword_index, entry);
		}

		if term_chars >= EDIT_MATCH_MIN_CHARS {
			let close = term_chars >= CLOSE_EDIT_MIN_CHARS;
			let edits = Levenshtein::new(term.as_str(), 1)?;
			let mut stream = map.search(edits).into_stream();
			while let Some((_, keyword_index)) = stream.next() {
				let entry = matched.entry(keyword_index).or_insert((0, false));
				entry.0 = entry.0.max(EDIT_MATCH);
				entry.1 |= close;
			}
		}

		// For each document: its best keyword of this term, and whether one
		// of its keywords is a close match.
		let mut best: HashMap<usize, (u64, bool)> = HashMap::new();
		for (keyword_index, (quality, close)) in matched {
			for posting in &index.keyword_to_documents[keyword_index as usize] {
				let contribution = match ranking {
					Ranking::MatchedTerms => quality * keyword_weight(posting.stored),
					Ranking::Bm25 => {
						let place = match posting.place() {
							Place::Body => 0,
							Place::Title => BM25_TITLE_OCCURRENCES,
							Place::Explicit => BM25_EXPLICIT_OCCURRENCES,
						};
						let length = index
							.document_lengths
							.get(posting.document)
							.copied()
							.unwrap_or(0);
						let value = bm25_value(
							u64::from(posting.count()) + place,
							length_ratio(length, total_length, total_documents),
						);
						let part = if close { 1 } else { BM25_WEAK_MATCH_PART };
						quality * value / part
					}
				};
				let entry = best.entry(posting.document).or_insert((0, false));
				entry.0 = entry.0.max(contribution);
				entry.1 |= close;
			}
		}

		let weight = match ranking {
			Ranking::MatchedTerms => term_weight(total_documents, best.len()),
			Ranking::Bm25 => bm25_term_weight(total_documents, best.len()),
		};
		for (document_index, (contribution, close)) in best {
			let entry = documents.entry(document_index).or_insert((0, 0));
			entry.0 += usize::from(close);
			entry.1 += contribution * weight;
		}
	}

	// The most closely matched terms first, if the ranking has that key,
	// then the score, then the position in the index, so the order is total.
	let mut documents: Vec<(usize, usize, u64)> = documents
		.into_iter()
		.map(|(document_index, (terms, score))| (document_index, terms, score))
		.collect();
	documents.sort_by(|a, b| {
		let terms = match ranking {
			Ranking::MatchedTerms => b.1.cmp(&a.1),
			Ranking::Bm25 => std::cmp::Ordering::Equal,
		};
		terms.then(b.2.cmp(&a.2)).then(a.0.cmp(&b.0))
	});
	documents.truncate(max_results);

	let mut result: Vec<ScoredDocument> = Vec::new();

	for (document_index, matched_terms, score) in documents {
		let title = index
			.document_strings
			.get(document_index * 4)
			.ok_or("Failed to get document title")?;
		let category = index
			.document_strings
			.get(document_index * 4 + 1)
			.ok_or("Failed to get document category")?;
		let href = index
			.document_strings
			.get(document_index * 4 + 2)
			.ok_or("Failed to get document href")?;
		let body = index
			.document_strings
			.get(document_index * 4 + 3)
			.ok_or("Failed to get document body")?;

		result.push(ScoredDocument {
			document: Document {
				title,
				category,
				href,
				body,
				keywords: None,
				language: None,
			},
			score: score as f32
				/ match ranking {
					Ranking::MatchedTerms => SCORE_UNIT,
					Ranking::Bm25 => BM25_SCORE_UNIT,
				},
			matched_terms,
		});
	}

	Ok(result)
}

/// Search the index: the documents of [`search_scored`], the best first.
#[cfg(any(feature = "wasm", feature = "native", test))]
pub fn search(
	index: &Index,
	query: &str,
	max_results: usize,
) -> Result<Vec<Document>, Box<dyn std::error::Error>> {
	Ok(
		search_scored(index, query, max_results)?
			.into_iter()
			.map(|scored| scored.document)
			.collect(),
	)
}

#[cfg(test)]
mod tests;
