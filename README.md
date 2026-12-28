# docfind

A high-performance document search engine built in Rust with WebAssembly support. Combines full-text search using FST (Finite State Transducers) with FSST compression for efficient storage and fast fuzzy matching capabilities.

## Live Demo

Check out the [interactive demo](https://microsoft.github.io/docfind/). The demo showcases docfind searching through 50,000 news articles from the AG News dataset, running entirely in your browser with WebAssembly.

**Demo Performance Metrics:**
- **Dataset**: 50,000 news articles (AG News Classification Dataset)
- **Dataset Size**: 17.14 MB ([uncompressed JSON](https://github.com/microsoft/docfind/raw/refs/heads/main/static/documents.json))
- **Index Size**: 11.48 MB ([WASM file](https://github.com/microsoft/docfind/raw/refs/heads/main/static/docfind_bg.wasm))
- **Compressed Size**: 5.20 MB ([compressed with Brotli](https://github.com/microsoft/docfind/raw/refs/heads/main/static/docfind_bg.wasm.br))
- **Index Build Time**: ~1.1 seconds
- **Load Time**: ~100ms (depending on network and browser)
- **Search Speed**: ~1-3ms per query

## Features

- **Fast Fuzzy Search**: Uses FST for efficient keyword matching with Levenshtein distance support
- **Compact Storage**: FSST compression reduces index size while maintaining fast decompression
- **RAKE Keyword Extraction**: Automatic keyword extraction from document content using the RAKE algorithm
- **WebAssembly Ready**: Compile to WASM for browser-based search with no server required
- **Standalone CLI Tool**: Self-contained CLI tool to build a .wasm file out of a collection of documents, no Rust tooling required

## Installation

### Quick Install

**macOS/Linux:**
```bash
curl -fsSL https://microsoft.github.io/docfind/install.sh | sh
```

**Windows (PowerShell):**
```powershell
irm https://microsoft.github.io/docfind/install.ps1 | iex
```

The installer will:
- Download the latest release binary for your platform
- Install it to `~/.local/bin` (Unix) or `~\.docfind\bin` (Windows)
- Provide instructions for adding it to your PATH if needed

### Manual Installation

Download the binary for your platform from the [latest release](https://github.com/microsoft/docfind/releases/latest):

- **macOS (Intel)**: `docfind-x86_64-apple-darwin`
- **macOS (Apple Silicon)**: `docfind-aarch64-apple-darwin`
- **Linux (x64)**: `docfind-x86_64-unknown-linux-musl`
- **Linux (ARM64)**: `docfind-aarch64-unknown-linux-musl`
- **Windows (x64)**: `docfind-x86_64-pc-windows-msvc.exe`
- **Windows (ARM64)**: `docfind-aarch64-pc-windows-msvc.exe`

Rename it to `docfind` (or `docfind.exe` on Windows), make it executable, and place it in your PATH.

### Building from Source

#### Prerequisites

Before building from source, ensure you have the following installed:

1. **Rust** - [rustup.rs](https://rustup.rs/)
2. **wasm-pack** - [drager.github.io/wasm-pack](https://drager.github.io/wasm-pack/)
3. **Node.js** - [nodejs.org](https://nodejs.org/) (required for esbuild)

#### Build

```bash
./scripts/build.sh
```

The compiled binary will be available at `./target/release/docfind`.

## Usage

### Creating a Search Index

Prepare a JSON file with your documents:

```json
[
  {
    "title": "Getting Started",
    "category": "docs",
    "href": "/docs/getting-started",
    "body": "This guide will help you get started."
    },
    {
    "title": "API Reference",
    "category": "reference",
    "href": "/docs/api",
    "body": "Complete API documentation for all search functions and configuration options."
    }
]
```

A document may also carry `"keywords"`, a list of words the page should match, and `"language"`. A language tag whose primary subtag is `de` (`"de"`, `"de-CH"`) reads the body and title with German stop words; anything else, or none, uses English. Body keywords come from phrases of one or two words between stop words and punctuation, so a run of three or more content words is not searchable on its own.

Build the index and generate a WASM module:

```bash
docfind documents.json output
```

The CLI extracts the keywords of the documents on all CPU cores. Set `RAYON_NUM_THREADS` to use fewer, for example `RAYON_NUM_THREADS=1` for one thread. The index is the same for every thread count.

This creates:
- `output/docfind.js` - JavaScript bindings
- `output/docfind_bg.wasm` - WebAssembly module with embedded index

### Using in the Browser

```html
<script type="module">
  import search from 'docfind.js';
  
  const documents = await search('needle');
  console.log(documents);
</script>
```

## How It Works

```mermaid
flowchart LR
    A([documents.json]) --> B[docfind]
    B --> C[Keyword Extraction<br/>RAKE]
    B --> E[FSST Compression<br/>document strings]
    C --> D[FST Map<br/>keywords → docs]
    D --> F[[Index]]
    E --> F
    F --> G([docfind_bg.wasm<br/>+ docfind.js])
    
    style A fill:#e1f5ff
    style G fill:#e1f5ff
    style F fill:#ffffcc
```

1. **Indexing Phase** (CLI):
   - Extracts keywords from document titles, categories, and bodies
   - Uses RAKE algorithm to identify important multi-word phrases
   - Assigns relevance scores based on keyword source (metadata > title > body)
   - Builds an FST mapping keywords to document indices
   - Compresses all document strings using FSST
   - Counts each keyword in the body of each document, and the words of each body
   - Serializes the index using Postcard (binary format), after a mark with the version of the format

2. **Embedding Phase** (CLI):
   - Parses the pre-compiled WASM module
   - Expands WASM memory to accommodate the index
   - Patches global variables (`INDEX_BASE`, `INDEX_LEN`) with actual values
   - Adds the index as a new data segment in the WASM binary

3. **Search Phase** (WASM):
   - Deserializes the embedded index on first use
   - Matches each term of the query with the keywords: an equal keyword, a keyword that starts with the term, and, for a term of three or more characters, a keyword one edit away (Levenshtein automaton)
   - Ranks the documents: first by the number of terms that a document matches closely, then by a score
   - Decompresses matching document strings on demand
   - Returns ranked results as JavaScript objects

### Ranking

A query is split into terms: each word, and the full query, which finds a keyword of two words. The results are in this order:

1. **The number of closely matched terms.** A document that matches each word of the query comes before a document that matches one word many times. A match is close when the keyword is the term, when it is the term and a short ending (`render` and `renders`, not `rendering`), or, for a term of four or more characters, when it is one edit away. A weaker match adds to the score only. So a question in full words, as "how do I enable hot reload", finds the pages on `hot` and `reload`: `do` and `i` start many keywords, and those matches are not close.
2. **The score.** For each term, a document counts only its best keyword. The score of that keyword depends on three things:
   - the match: an equal keyword counts more than a keyword that starts with the term, and that counts more than a keyword one edit away;
   - the source of the keyword: metadata and title words count more than body keywords;
   - the term: a term that few documents hold counts more than a term that most documents hold.
3. **The position in the index**, so that the order is always the same.

The score uses integers only, so the native library and the WASM module give the same order.

`docfind_core::search` returns the documents. `docfind_core::search_scored` returns each document with its score and its number of closely matched terms. A score has meaning only inside one search.

### A full-text index and the BM25 order

The order above fits an index of the keywords of each page and a query of a few words, as in a search box. A program that asks a question in full words needs more: each word of each page, and an order that reads how often a page holds a word. The library has both. The CLI and the WASM module do not use them.

- **`IndexConfig::full_text`** makes each word of a body a keyword, not only the words that the budgets keep. Stop words and words of one character stay out. The index is larger: about 1.3 times for a site of 1,900 pages.
- **`IndexConfig::split_names`**, with `full_text`, also makes a keyword of each part of a word that a full stop, a slash, or another mark divides. A search for `state_file` then finds `auth.session.state_file`.
- **`docfind_core::search_ranked`** with `Ranking::Bm25` uses a BM25 score and no other key. The terms match the keywords as above. Then:
  - the score of a term grows with the number of times the document holds the keyword, and less in a long document (`k1 = 1.2`, `b = 0.75`);
  - a title word counts as 3 more occurrences, and an explicit keyword as 5;
  - a match that is not close counts for a quarter;
  - a term that few documents hold counts more.

  `Ranking::MatchedTerms` is the order of `search_scored`.

The BM25 score uses integers with 16 binary places, so the native library and a 32-bit target give the same scores. The library does not normalize text: give it the documents and the query in one Unicode form (NFC).

### The format of the index

Each index has the counts and the lengths, with and without `full_text`. Its bytes start with a mark and the version of the format, which is 2. An index of version 0.5 has no mark. This version refuses such an index, and version 0.5 refuses an index of this version: build the index again when you change the version of the library. The files of a browser (`docfind_bg.wasm` with its index) always come from one version.

## Dependencies

- **fst**: Fast finite state transducer library with Levenshtein support
- **fsst-rs**: Fast string compression for text data
- **rake**: Rapid Automatic Keyword Extraction algorithm
- **serde/postcard**: Efficient serialization
- **wasm-bindgen**: WebAssembly bindings for Rust
- **wasm-encoder/wasmparser**: WASM manipulation tools

## Performance

The combination of FST and FSST provides:
- Sub-millisecond search times for typical queries
- 60-80% compression ratio for document storage
- Instant startup with lazy index loading
- Zero network requests after initial load

## Star History

[![Star History Chart](https://api.star-history.com/svg?repos=microsoft/docfind&type=Date)](https://star-history.com/#microsoft/docfind&Date)

## References

### Prior Art

This project builds on the rich ecosystem of search technologies:

- **[Algolia](https://www.algolia.com/)** - Server-side search-as-a-service platform
- **[TypeSense](https://typesense.org/)** - Open-source server-side search engine
- **[Lunr.js](https://lunrjs.com/)** - Client-side full-text search library for JavaScript
- **[Stork Search](https://stork-search.net/)** - WebAssembly-powered search for static sites
- **[Tinysearch](https://endler.dev/2019/tinysearch/)** - Minimalist WASM-based search engine

### Technical Foundations

Key technologies and concepts that inspired and power docfind:

- **[Finite State Transducers](https://burntsushi.net/transducers/)** - Andrew Gallant's comprehensive article on FSTs, the core data structure for efficient search
- **[RAKE Algorithm](https://docs.rs/rake/latest/rake/)** - Rapid Automatic Keyword Extraction for identifying important phrases
- **[FSST Compression](https://docs.rs/fsst-rs/latest/fsst/index.html)** - Fast Static Symbol Table compression for efficient text storage
