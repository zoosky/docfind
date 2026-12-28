mod tests {
	use crate::Index;
	use crate::{Document, FsstStrVec, Place, Posting};
	use crate::{build_index, search};

	// ========================================================================
	// SECTION 1: Basic Sanity Tests - FsstStrVec
	// ========================================================================

	#[test]
	fn test_fsst_str_vec_basic() {
		// Simple sanity test for FsstStrVec

		let strings = vec!["hello", "world", "rust", "search"];
		let vec = FsstStrVec::from_strings(&strings);

		assert_eq!(vec.len(), 4);

		assert_eq!(vec.get(0), Some("hello".to_string()));
		assert_eq!(vec.get(1), Some("world".to_string()));
		assert_eq!(vec.get(2), Some("rust".to_string()));
		assert_eq!(vec.get(3), Some("search".to_string()));
	}

	#[test]
	fn test_fsst_str_vec_out_of_bounds() {
		// Test that getting an out-of-bounds index returns None
		let strings = vec!["hello", "world"];
		let vec = FsstStrVec::from_strings(&strings);

		assert_eq!(vec.get(5), None);
		assert_eq!(vec.get(100), None);
	}

	#[test]
	fn test_fsst_str_vec_empty() {
		// Test behavior with empty vector
		let strings: Vec<&str> = vec![];
		let vec = FsstStrVec::from_strings(&strings);

		assert_eq!(vec.len(), 0);
		assert_eq!(vec.get(0), None);
	}

	#[test]
	fn test_fsst_str_vec_single_item() {
		// Test with a single string
		let strings = vec!["solo"];
		let vec = FsstStrVec::from_strings(&strings);

		assert_eq!(vec.len(), 1);
		assert_eq!(vec.get(0), Some("solo".to_string()));
		assert_eq!(vec.get(1), None);
	}

	#[test]
	fn test_fsst_str_vec_long_strings() {
		// Test with longer strings to verify compression works
		let strings = vec![
			"This is a much longer string that should compress well with FSST",
			"Another long string with similar patterns and repeated words",
			"The third long string continues the pattern with more text",
		];
		let vec = FsstStrVec::from_strings(&strings);

		assert_eq!(vec.len(), 3);
		assert_eq!(vec.get(0), Some(strings[0].to_string()));
		assert_eq!(vec.get(1), Some(strings[1].to_string()));
		assert_eq!(vec.get(2), Some(strings[2].to_string()));
	}

	#[test]
	fn test_fsst_str_vec_unicode() {
		// Test with Unicode strings
		let strings = vec!["Hello 世界", "Rust 🦀", "Café ☕"];
		let vec = FsstStrVec::from_strings(&strings);

		assert_eq!(vec.len(), 3);
		assert_eq!(vec.get(0), Some("Hello 世界".to_string()));
		assert_eq!(vec.get(1), Some("Rust 🦀".to_string()));
		assert_eq!(vec.get(2), Some("Café ☕".to_string()));
	}

	// ========================================================================
	// SECTION 2: Document Structure Tests
	// ========================================================================

	#[test]
	fn test_document_creation() {
		// Test that we can create Document structs
		let doc = Document {
			title: "Test Document".to_string(),
			category: "Test".to_string(),
			href: "/test".to_string(),
			body: "This is a test document body".to_string(),
			keywords: Some(vec!["test".to_string(), "document".to_string()]),
			language: None,
		};

		assert_eq!(doc.title, "Test Document");
		assert_eq!(doc.category, "Test");
		assert_eq!(doc.href, "/test");
		assert_eq!(doc.body, "This is a test document body");
		assert_eq!(
			doc.keywords,
			Some(vec!["test".to_string(), "document".to_string()])
		);
	}

	#[test]
	fn test_document_serialization() {
		// Test document serialization/deserialization
		let doc = Document {
			title: "Test".to_string(),
			category: "Category".to_string(),
			href: "/link".to_string(),
			body: "Body text".to_string(),
			keywords: Some(vec!["test".to_string(), "example".to_string()]),
			language: None,
		};

		let serialized = serde_json::to_string(&doc).unwrap();
		let deserialized: Document = serde_json::from_str(&serialized).unwrap();

		assert_eq!(doc.title, deserialized.title);
		assert_eq!(doc.category, deserialized.category);
		assert_eq!(doc.href, deserialized.href);
		assert_eq!(doc.body, deserialized.body);
		assert_eq!(doc.keywords, deserialized.keywords);
	}

	// ========================================================================
	// SECTION 3: Index Building Tests
	// ========================================================================

	#[test]
	fn test_build_index_simple() {
		// Test building a simple index with a few documents

		let documents = vec![
			Document {
				title: "Rust Programming".to_string(),
				category: "Documentation".to_string(),
				href: "/docs/rust".to_string(),
				body: "Learn Rust programming language".to_string(),
				keywords: Some(vec!["rust".to_string(), "programming".to_string()]),
				language: None,
			},
			Document {
				title: "Python Guide".to_string(),
				category: "Documentation".to_string(),
				href: "/docs/python".to_string(),
				body: "Python is a versatile programming language".to_string(),
				keywords: Some(vec!["python".to_string(), "guide".to_string()]),
				language: None,
			},
		];

		let index = build_index(documents);
		assert!(index.is_ok());

		let index = index.unwrap();
		assert_eq!(index.document_strings.len(), 8); // 4 strings per document * 2 documents
	}

	#[test]
	fn test_build_index_empty() {
		// Test building an index with no documents
		let documents: Vec<Document> = vec![];
		let index = build_index(documents);
		assert!(index.is_ok());

		let index = index.unwrap();
		assert_eq!(index.document_strings.len(), 0);
	}

	#[test]
	fn test_build_index_single_document() {
		// Test building an index with a single document
		let documents = vec![Document {
			title: "Single Document".to_string(),
			category: "Test".to_string(),
			href: "/single".to_string(),
			body: "This is the only document".to_string(),
			keywords: Some(vec!["single".to_string(), "document".to_string()]),
			language: None,
		}];

		let index = build_index(documents);
		assert!(index.is_ok());

		let index = index.unwrap();
		assert_eq!(index.document_strings.len(), 4); // title, category, href, body
	}

	#[test]
	fn test_build_index_duplicate_titles() {
		// Test with documents that have similar or duplicate titles
		let documents = vec![
			Document {
				title: "Getting Started".to_string(),
				category: "Guide".to_string(),
				href: "/guide1".to_string(),
				body: "First guide".to_string(),
				keywords: Some(vec!["getting".to_string(), "started".to_string()]),
				language: None,
			},
			Document {
				title: "Getting Started".to_string(),
				category: "Tutorial".to_string(),
				href: "/tutorial1".to_string(),
				body: "First tutorial".to_string(),
				keywords: Some(vec!["getting".to_string(), "started".to_string()]),
				language: None,
			},
		];

		let index = build_index(documents);
		assert!(index.is_ok());
	}

	// ========================================================================
	// SECTION 4: Index Serialization Tests
	// ========================================================================

	#[test]
	fn test_index_serialization() {
		// Test that we can serialize and deserialize an index

		let documents = vec![Document {
			title: "Test Document".to_string(),
			category: "Test".to_string(),
			href: "/test".to_string(),
			body: "This is a test document".to_string(),
			keywords: Some(vec!["test".to_string(), "document".to_string()]),
			language: None,
		}];

		let index = build_index(documents).unwrap();

		// Create a buffer to serialize to
		let buffer = index.to_bytes().unwrap();
		assert!(!buffer.is_empty());

		// Try to deserialize from the buffer
		let deserialized = Index::from_bytes(&buffer);
		assert!(deserialized.is_ok());

		let deserialized_index = deserialized.unwrap();
		assert_eq!(
			deserialized_index.document_strings.len(),
			index.document_strings.len()
		);
	}

	#[test]
	fn test_index_serialization_roundtrip() {
		// Test that we can serialize and deserialize multiple times
		let documents = vec![
			Document {
				title: "Document One".to_string(),
				category: "Category A".to_string(),
				href: "/doc1".to_string(),
				body: "Content for document one".to_string(),
				keywords: Some(vec!["document".to_string(), "one".to_string()]),
				language: None,
			},
			Document {
				title: "Document Two".to_string(),
				category: "Category B".to_string(),
				href: "/doc2".to_string(),
				body: "Content for document two".to_string(),
				keywords: Some(vec!["document".to_string(), "two".to_string()]),
				language: None,
			},
		];

		let original_index = build_index(documents).unwrap();

		// First roundtrip
		let buffer1 = original_index.to_bytes().unwrap();
		let index1 = Index::from_bytes(&buffer1).unwrap();

		// Second roundtrip
		let buffer2 = index1.to_bytes().unwrap();
		let index2 = Index::from_bytes(&buffer2).unwrap();

		// Verify the data is consistent
		assert_eq!(
			index2.document_strings.len(),
			original_index.document_strings.len()
		);
	}

	// ========================================================================
	// SECTION 5: Simple Search Tests
	// ========================================================================

	#[test]
	fn test_search_single_word() {
		// Test searching for a single word
		let documents = vec![
			Document {
				title: "Rust Programming".to_string(),
				category: "Documentation".to_string(),
				href: "/docs/rust".to_string(),
				body: "Learn Rust programming language".to_string(),
				keywords: Some(vec!["rust".to_string(), "programming".to_string()]),
				language: None,
			},
			Document {
				title: "Python Guide".to_string(),
				category: "Documentation".to_string(),
				href: "/docs/python".to_string(),
				body: "Python is a versatile programming language".to_string(),
				keywords: Some(vec!["python".to_string(), "guide".to_string()]),
				language: None,
			},
		];

		let index = build_index(documents).unwrap();
		let results = search(&index, "Rust", 10).unwrap();

		assert!(!results.is_empty());
		assert_eq!(results[0].title, "Rust Programming");
		assert_eq!(results[0].href, "/docs/rust");
	}

	#[test]
	fn test_search_case_insensitive() {
		// Test that search is case-insensitive
		let documents = vec![Document {
			title: "JavaScript Tutorial".to_string(),
			category: "Tutorials".to_string(),
			href: "/tutorials/javascript".to_string(),
			body: "Learn JavaScript programming".to_string(),
			keywords: Some(vec!["javascript".to_string(), "tutorial".to_string()]),
			language: None,
		}];

		let index = build_index(documents).unwrap();

		let results_lower = search(&index, "javascript", 10).unwrap();
		let results_upper = search(&index, "JAVASCRIPT", 10).unwrap();
		let results_mixed = search(&index, "JavaScript", 10).unwrap();

		assert!(!results_lower.is_empty());
		assert!(!results_upper.is_empty());
		assert!(!results_mixed.is_empty());

		// All should find the same document
		assert_eq!(results_lower[0].href, "/tutorials/javascript");
		assert_eq!(results_upper[0].href, "/tutorials/javascript");
		assert_eq!(results_mixed[0].href, "/tutorials/javascript");
	}

	#[test]
	fn test_search_no_results() {
		// Test searching for something that doesn't exist
		let documents = vec![Document {
			title: "Rust Programming".to_string(),
			category: "Documentation".to_string(),
			href: "/docs/rust".to_string(),
			body: "Learn Rust programming language".to_string(),
			keywords: Some(vec!["rust".to_string(), "programming".to_string()]),
			language: None,
		}];

		let index = build_index(documents).unwrap();
		let results = search(&index, "NonexistentKeyword", 10).unwrap();

		assert!(results.is_empty());
	}

	#[test]
	fn test_search_empty_query() {
		// Test searching with an empty query
		let documents = vec![Document {
			title: "Test Document".to_string(),
			category: "Test".to_string(),
			href: "/test".to_string(),
			body: "Test content".to_string(),
			keywords: Some(vec!["test".to_string(), "document".to_string()]),
			language: None,
		}];

		let index = build_index(documents).unwrap();
		let results = search(&index, "", 10).unwrap();

		// Empty query should return no results (or possibly all results depending on implementation)
		// Just verify it doesn't crash
		assert!(results.len() <= 1);
	}

	// ========================================================================
	// SECTION 6: Multi-word and Phrase Search Tests
	// ========================================================================

	#[test]
	fn test_search_multiple_words() {
		// Test searching for multiple words
		let documents = vec![
			Document {
				title: "VS Code Extensions".to_string(),
				category: "Documentation".to_string(),
				href: "/docs/extensions".to_string(),
				body: "Learn how to create VS Code extensions with comprehensive guides".to_string(),
				keywords: Some(vec![
					"vs".to_string(),
					"code".to_string(),
					"extensions".to_string(),
				]),
				language: None,
			},
			Document {
				title: "VS Code Settings".to_string(),
				category: "Documentation".to_string(),
				href: "/docs/settings".to_string(),
				body: "Configure your VS Code settings for optimal development experience".to_string(),
				keywords: Some(vec![
					"vs".to_string(),
					"code".to_string(),
					"settings".to_string(),
				]),
				language: None,
			},
			Document {
				title: "Python Guide".to_string(),
				category: "Documentation".to_string(),
				href: "/docs/python".to_string(),
				body: "Python is a versatile programming language".to_string(),
				keywords: Some(vec!["python".to_string(), "guide".to_string()]),
				language: None,
			},
		];

		let index = build_index(documents).unwrap();
		let results = search(&index, "VS Code", 10).unwrap();

		// Should find both VS Code documents
		assert!(results.len() >= 2);
		assert!(results.iter().any(|d| d.href == "/docs/extensions"));
		assert!(results.iter().any(|d| d.href == "/docs/settings"));
	}

	#[test]
	fn test_search_partial_word_match() {
		// Test that partial word matches work
		let documents = vec![Document {
			title: "Debugging in VS Code".to_string(),
			category: "Documentation".to_string(),
			href: "/docs/debugging".to_string(),
			body: "Debug your applications with powerful debugging tools".to_string(),
			keywords: Some(vec![
				"debugging".to_string(),
				"vs".to_string(),
				"code".to_string(),
			]),
			language: None,
		}];

		let index = build_index(documents).unwrap();
		let results = search(&index, "debug", 10).unwrap();

		// Should find documents with "debugging" and "debug"
		assert!(!results.is_empty());
	}

	// ========================================================================
	// SECTION 7: Ranking and Relevance Tests
	// ========================================================================

	#[test]
	fn test_search_title_match_ranks_higher() {
		// Test that title matches rank higher than body matches
		let documents = vec![
			Document {
				title: "Python Tutorial".to_string(),
				category: "Tutorials".to_string(),
				href: "/tutorials/python".to_string(),
				body: "Learn programming with this tutorial".to_string(),
				keywords: Some(vec!["python".to_string(), "tutorial".to_string()]),
				language: None,
			},
			Document {
				title: "Getting Started".to_string(),
				category: "Documentation".to_string(),
				href: "/docs/start".to_string(),
				body: "This guide covers Python basics and advanced features".to_string(),
				keywords: Some(vec!["getting".to_string(), "started".to_string()]),
				language: None,
			},
		];

		let index = build_index(documents).unwrap();
		let results = search(&index, "Python", 10).unwrap();

		// Document with "Python" in title should rank first
		assert!(!results.is_empty());
		assert_eq!(results[0].href, "/tutorials/python");
	}

	#[test]
	fn test_search_multiple_keyword_matches() {
		// Test that documents matching multiple keywords rank higher
		let documents = vec![
			Document {
				title: "VS Code Debugging".to_string(),
				category: "Documentation".to_string(),
				href: "/docs/debugging".to_string(),
				body: "Debug VS Code extensions".to_string(),
				keywords: Some(vec![
					"vs".to_string(),
					"code".to_string(),
					"debugging".to_string(),
				]),
				language: None,
			},
			Document {
				title: "VS Code Overview".to_string(),
				category: "Documentation".to_string(),
				href: "/docs/overview".to_string(),
				body: "Introduction to the editor".to_string(),
				keywords: Some(vec![
					"vs".to_string(),
					"code".to_string(),
					"overview".to_string(),
				]),
				language: None,
			},
			Document {
				title: "Debugging Guide".to_string(),
				category: "Tutorials".to_string(),
				href: "/tutorials/debug".to_string(),
				body: "General debugging techniques".to_string(),
				keywords: Some(vec!["debugging".to_string(), "guide".to_string()]),
				language: None,
			},
		];

		let index = build_index(documents).unwrap();
		let results = search(&index, "VS Code debugging", 10).unwrap();

		// Document with all three keywords should rank first
		assert!(!results.is_empty());
		assert_eq!(results[0].href, "/docs/debugging");
	}

	#[test]
	fn test_search_max_results_limit() {
		// Test that max_results parameter limits results correctly
		let documents = vec![
			Document {
				title: "Guide One".to_string(),
				category: "Guides".to_string(),
				href: "/guide1".to_string(),
				body: "First guide about programming".to_string(),
				keywords: Some(vec!["guide".to_string(), "one".to_string()]),
				language: None,
			},
			Document {
				title: "Guide Two".to_string(),
				category: "Guides".to_string(),
				href: "/guide2".to_string(),
				body: "Second guide about programming".to_string(),
				keywords: Some(vec!["guide".to_string(), "two".to_string()]),
				language: None,
			},
			Document {
				title: "Guide Three".to_string(),
				category: "Guides".to_string(),
				href: "/guide3".to_string(),
				body: "Third guide about programming".to_string(),
				keywords: Some(vec!["guide".to_string(), "three".to_string()]),
				language: None,
			},
			Document {
				title: "Guide Four".to_string(),
				category: "Guides".to_string(),
				href: "/guide4".to_string(),
				body: "Fourth guide about programming".to_string(),
				keywords: Some(vec!["guide".to_string(), "four".to_string()]),
				language: None,
			},
		];

		let index = build_index(documents).unwrap();

		let results_2 = search(&index, "guide", 2).unwrap();
		let results_3 = search(&index, "guide", 3).unwrap();
		let results_10 = search(&index, "guide", 10).unwrap();

		assert!(results_2.len() <= 2);
		assert!(results_3.len() <= 3);
		assert!(results_10.len() <= 10);
	}

	// ========================================================================
	// SECTION 8: Complex Search Query Tests
	// ========================================================================

	#[test]
	fn test_search_technical_terms() {
		// Test searching for technical terms and acronyms
		let documents = vec![
			Document {
				title: "TypeScript Configuration".to_string(),
				category: "Documentation".to_string(),
				href: "/docs/typescript".to_string(),
				body: "Configure TypeScript with tsconfig.json for your project".to_string(),
				keywords: Some(vec!["typescript".to_string(), "configuration".to_string()]),
				language: None,
			},
			Document {
				title: "JavaScript Basics".to_string(),
				category: "Tutorials".to_string(),
				href: "/tutorials/javascript".to_string(),
				body: "Learn JavaScript fundamentals".to_string(),
				keywords: Some(vec!["javascript".to_string(), "basics".to_string()]),
				language: None,
			},
			Document {
				title: "Language Support".to_string(),
				category: "Documentation".to_string(),
				href: "/docs/languages".to_string(),
				body: "VS Code supports TypeScript, JavaScript, and many other languages".to_string(),
				keywords: Some(vec!["language".to_string(), "support".to_string()]),
				language: None,
			},
		];

		let index = build_index(documents).unwrap();
		let results = search(&index, "TypeScript", 10).unwrap();

		assert!(!results.is_empty());
		assert!(results.iter().any(|d| d.href == "/docs/typescript"));
	}

	#[test]
	fn test_search_with_special_characters() {
		// Test searching with special characters
		let documents = vec![
			Document {
				title: "C++ Programming".to_string(),
				category: "Documentation".to_string(),
				href: "/docs/cpp".to_string(),
				body: "Learn C++ programming language".to_string(),
				keywords: Some(vec!["c++".to_string(), "programming".to_string()]),
				language: None,
			},
			Document {
				title: "C# Guide".to_string(),
				category: "Documentation".to_string(),
				href: "/docs/csharp".to_string(),
				body: "C# development with .NET".to_string(),
				keywords: Some(vec!["c#".to_string(), "guide".to_string()]),
				language: None,
			},
		];

		let index = build_index(documents).unwrap();
		let results_cpp = search(&index, "C++", 10);
		let results_csharp = search(&index, "C#", 10);

		// Should handle special characters gracefully
		assert!(results_cpp.is_ok() as bool);
		assert!(results_csharp.is_ok() as bool);
	}

	#[test]
	fn test_search_compound_keywords() {
		// Test searching for compound keywords and multi-word phrases
		let documents = vec![
			Document {
				title: "Remote Development Setup".to_string(),
				category: "Tutorials".to_string(),
				href: "/tutorials/remote-dev".to_string(),
				body: "Set up remote development environment for distributed teams".to_string(),
				keywords: Some(vec![
					"remote".to_string(),
					"development".to_string(),
					"setup".to_string(),
				]),
				language: None,
			},
			Document {
				title: "Development Environment".to_string(),
				category: "Documentation".to_string(),
				href: "/docs/environment".to_string(),
				body: "Configure your local development environment".to_string(),
				keywords: Some(vec!["development".to_string(), "environment".to_string()]),
				language: None,
			},
			Document {
				title: "Remote Connections".to_string(),
				category: "Documentation".to_string(),
				href: "/docs/remote".to_string(),
				body: "Connect to remote servers and containers".to_string(),
				keywords: Some(vec!["remote".to_string(), "connections".to_string()]),
				language: None,
			},
		];

		let index = build_index(documents).unwrap();
		let results = search(&index, "remote development", 10).unwrap();

		// Should find the document that has both keywords together
		assert!(!results.is_empty());
		assert_eq!(results[0].href, "/tutorials/remote-dev");
	}

	#[test]
	fn test_search_with_stopwords() {
		// Test that common stop words don't interfere with search
		let documents = vec![Document {
			title: "Getting Started with VS Code".to_string(),
			category: "Tutorials".to_string(),
			href: "/tutorials/start".to_string(),
			body: "This is a guide to help you get started with the editor".to_string(),
			keywords: Some(vec![
				"getting".to_string(),
				"started".to_string(),
				"vs".to_string(),
				"code".to_string(),
			]),
			language: None,
		}];

		let index = build_index(documents).unwrap();
		let results = search(&index, "getting started with vscode", 10).unwrap();

		// Should find results despite stop words like "with", "the", "a"
		assert!(!results.is_empty());
	}

	#[test]
	fn test_search_with_numbers() {
		// Test searching with version numbers and numeric values
		let documents = vec![
			Document {
				title: "Node.js 18 Features".to_string(),
				category: "Updates".to_string(),
				href: "/updates/nodejs18".to_string(),
				body: "New features in Node.js version 18 release".to_string(),
				keywords: Some(vec![
					"node.js".to_string(),
					"18".to_string(),
					"features".to_string(),
				]),
				language: None,
			},
			Document {
				title: "Node.js 16 Support".to_string(),
				category: "Updates".to_string(),
				href: "/updates/nodejs16".to_string(),
				body: "Long-term support for Node.js 16".to_string(),
				keywords: Some(vec![
					"node.js".to_string(),
					"16".to_string(),
					"support".to_string(),
				]),
				language: None,
			},
		];

		let index = build_index(documents).unwrap();
		let results = search(&index, "nodejs 18", 10).unwrap();

		assert!(!results.is_empty());
		// Should find the Node.js 18 document
		assert!(results.iter().any(|d| d.href.contains("nodejs18")));
	}

	#[test]
	fn test_search_long_query() {
		// Test with a longer, more natural language query
		let documents = vec![
			Document {
				title: "Remote SSH Extension".to_string(),
				category: "Extensions".to_string(),
				href: "/extensions/remote-ssh".to_string(),
				body: "Connect to remote servers via SSH and develop directly on remote machines"
					.to_string(),
				keywords: Some(vec![
					"remote".to_string(),
					"ssh".to_string(),
					"extension".to_string(),
				]),
				language: None,
			},
			Document {
				title: "SSH Key Setup".to_string(),
				category: "Documentation".to_string(),
				href: "/docs/ssh-keys".to_string(),
				body: "Configure SSH keys for secure remote connections".to_string(),
				keywords: Some(vec![
					"ssh".to_string(),
					"key".to_string(),
					"setup".to_string(),
				]),
				language: None,
			},
		];

		let index = build_index(documents).unwrap();
		let results = search(&index, "how do i connect to a remote server using ssh", 10).unwrap();

		// Should extract relevant keywords and find documents
		assert!(!results.is_empty());
	}

	// ========================================================================
	// SECTION 9: Edge Cases and Stress Tests
	// ========================================================================

	#[test]
	fn test_search_many_documents() {
		// Test with a larger number of documents
		let mut documents = Vec::new();
		for i in 0..100 {
			documents.push(Document {
				title: format!("Document {}", i).to_string(),
				category: format!("Category {}", i % 10).to_string(),
				href: format!("/doc{}", i).to_string(),
				body: format!("This is document number {} with some content", i).to_string(),
				keywords: Some(vec![format!("document{}", i).to_string()]),
				language: None,
			});
		}

		// Add a special document to search for
		documents.push(Document {
			title: "Special Search Target".to_string(),
			category: "Test".to_string(),
			href: "/special".to_string(),
			body: "This document should be easy to find".to_string(),
			keywords: Some(vec!["special".to_string(), "target".to_string()]),
			language: None,
		});

		let index = build_index(documents).unwrap();
		let results = search(&index, "special target", 10).unwrap();

		assert!(!results.is_empty());
		assert_eq!(results[0].href, "/special");
	}

	#[test]
	fn test_search_empty_fields() {
		// Test with documents that have empty fields
		let documents = vec![
			Document {
				title: "".to_string(),
				category: "Empty Title".to_string(),
				href: "/empty1".to_string(),
				body: "This document has no title".to_string(),
				keywords: Some(vec!["empty".to_string()]),
				language: None,
			},
			Document {
				title: "Empty Body".to_string(),
				category: "Test".to_string(),
				href: "/empty2".to_string(),
				body: "".to_string(),
				keywords: Some(vec!["empty".to_string(), "body".to_string()]),
				language: None,
			},
		];

		let index = build_index(documents);
		assert!(index.is_ok());

		let results = search(&index.unwrap(), "empty", 10).unwrap();
		// Should handle empty fields gracefully
		assert!(!results.is_empty());
	}

	#[test]
	fn test_search_whitespace_handling() {
		// Test that extra whitespace doesn't break search
		let documents = vec![Document {
			title: "Whitespace   Test".to_string(),
			category: "Test".to_string(),
			href: "/whitespace".to_string(),
			body: "Multiple   spaces   between   words".to_string(),
			keywords: Some(vec!["whitespace".to_string(), "test".to_string()]),
			language: None,
		}];

		let index = build_index(documents).unwrap();
		let results = search(&index, "  whitespace  test  ", 10).unwrap();

		assert!(!results.is_empty());
	}

	#[test]
	fn test_search_with_typo() -> Result<(), Box<dyn std::error::Error>> {
		let document_strings = FsstStrVec::from_strings(&vec![
			"Document 1",
			"Docs",
			"/doc1",
			"This is the first document.",
			"Document 2",
			"Docs",
			"/doc2",
			"This is the second document.",
			"Document 3",
			"Docs",
			"/doc3",
			"This is the third document.",
		]);

		let entry = |document, stored| Posting::new(document, stored, 1, Place::Body);
		let keyword_to_documents: Vec<Vec<Posting>> = vec![
			vec![entry(1, 1)],               // "language" appears in doc 1
			vec![entry(0, 10), entry(2, 4)], // "programming" appears in doc 0 and 2
			vec![entry(0, 5), entry(1, 3)],  // "rust" appears in doc 0 and 1
		];

		let mut fst_builder = fst::MapBuilder::memory();
		fst_builder.insert("language", 0).unwrap();
		fst_builder.insert("programming", 1).unwrap();
		fst_builder.insert("rust", 2).unwrap();
		let fst = fst_builder.into_inner()?;

		let index = Index {
			fst,
			document_strings,
			keyword_to_documents,
			document_lengths: vec![5; 3],
		};

		let results = search(&index, "lamguage", 10)?;
		assert_eq!(results.len(), 1, "Expected 1 result for 'lamguage'");

		Ok(())
	}

	/// Two indexes built from the same documents serialize to the same bytes.
	/// With many equal-score body keywords and a budget that keeps only a
	/// few, the subset RAKE's hash-ordered ties would keep differed between
	/// runs, and so did the index.
	#[test]
	fn build_index_is_deterministic_under_a_keyword_budget() {
		use crate::{Document, IndexConfig, build_index_with_config};
		let documents = || -> Vec<Document> {
			(0..40)
				.map(|n| {
					// Forty distinct words per body, split into one-word phrases by a
					// stop word, each scoring the same.
					let body = (0..40)
						.map(|w| format!("term{n}x{w}"))
						.collect::<Vec<_>>()
						.join(" and ");
					Document {
						title: format!("Document {n}"),
						category: "cat".to_string(),
						href: format!("/doc-{n}"),
						body,
						keywords: None,
						language: None,
					}
				})
				.collect()
		};
		let config = IndexConfig {
			single_word_budget: 3,
			multi_word_budget: 2,
			..IndexConfig::default()
		};
		// The control: without the budget the same corpus indexes differently,
		// which proves the budget cut, the path the ties matter on, ran.
		let unbudgeted = IndexConfig {
			single_word_budget: 40,
			multi_word_budget: 2,
			..IndexConfig::default()
		};
		let whole =
			postcard::to_allocvec(&build_index_with_config(documents(), &unbudgeted).unwrap()).unwrap();
		let first =
			postcard::to_allocvec(&build_index_with_config(documents(), &config).unwrap()).unwrap();
		assert_ne!(
			whole, first,
			"the budget kept fewer keywords than the corpus offers"
		);
		for _ in 0..5 {
			let again =
				postcard::to_allocvec(&build_index_with_config(documents(), &config).unwrap()).unwrap();
			assert!(
				again == first,
				"the index bytes are a function of the input: {} vs {} bytes",
				again.len(),
				first.len()
			);
		}
	}

	/// Equal-score keywords are kept in the order a reader meets them, not
	/// alphabetically: with a budget of two, a body that mentions "zebra"
	/// before "apple" keeps "zebra".
	#[test]
	fn budget_ties_keep_the_body_order() {
		use crate::{Document, IndexConfig, build_index_with_config, search};
		let documents = vec![Document {
			title: "Fruit".to_string(),
			category: "cat".to_string(),
			href: "/fruit".to_string(),
			body: "zebra and yak and apple and banana".to_string(),
			keywords: None,
			language: None,
		}];
		let config = IndexConfig {
			single_word_budget: 2,
			multi_word_budget: 0,
			..IndexConfig::default()
		};
		let index = build_index_with_config(documents, &config).unwrap();
		assert_eq!(
			search(&index, "zebra", 5).unwrap().len(),
			1,
			"first in the body, kept"
		);
		assert_eq!(
			search(&index, "yak", 5).unwrap().len(),
			1,
			"second in the body, kept"
		);
		assert_eq!(
			search(&index, "apple", 5).unwrap().len(),
			0,
			"past the budget, cut"
		);
	}

	fn german() -> crate::IndexConfig {
		crate::IndexConfig {
			language: "de".to_string(),
			..crate::IndexConfig::default()
		}
	}

	fn page(href: &str, title: &str, body: &str) -> crate::Document {
		crate::Document {
			title: title.to_string(),
			category: "c".to_string(),
			href: href.to_string(),
			body: body.to_string(),
			keywords: None,
			language: None,
		}
	}

	fn hrefs(index: &crate::Index, query: &str) -> Vec<String> {
		crate::search(index, query, 20)
			.unwrap()
			.into_iter()
			.map(|hit| hit.href)
			.collect()
	}

	/// Ten short German pages: a word that appears only in a body is found.
	/// Under the English stop list a German body came back as one candidate
	/// per clause, too long to keep, so only title words matched.
	#[test]
	fn german_body_words_are_searchable() {
		let filler = "Wir begleiten Menschen auf dem Weg zu mehr innerer Ruhe und \
		              Klarheit im Alltag, mit Zeit für Fragen und eigene Antworten.";
		let documents = || -> Vec<crate::Document> {
			(0..10)
				.map(|n| {
					let own = match n {
						0 => " Wenn der Stress steigt, melden sich die Alarme des Körpers.",
						1 => " Achtsamkeit hilft, den Wendepunkt früh zu erkennen.",
						2 => " Im Coaching lösen wir Blockaden Schritt für Schritt.",
						// Three or more content words in one clause: too long
						// to keep as one keyword, so its words must be.
						3 => " Beratung stärkt Resilienz nachhaltig spürbar.",
						// The second word of a kept pair: prefix matching
						// never reaches it inside "kostenloses erstgespräch".
						4 => " Ein kostenloses Erstgespräch.",
						_ => "",
					};
					page(
						&format!("/seite-{n}"),
						&format!("Seite {n} Verstehen"),
						&format!("{filler}{own}"),
					)
				})
				.collect()
		};
		let index = crate::build_index_with_config(documents(), &german()).unwrap();
		for (query, href) in [
			("Stress", "/seite-0"),
			("Alarme", "/seite-0"),
			("Achtsamkeit", "/seite-1"),
			("Wendepunkt", "/seite-1"),
			("Coaching", "/seite-2"),
			("Blockaden", "/seite-2"),
			("Resilienz", "/seite-3"),
			("nachhaltig", "/seite-3"),
			("Erstgespräch", "/seite-4"),
		] {
			assert_eq!(hrefs(&index, query), [href], "{query}");
		}
		assert_eq!(
			hrefs(&index, "Verstehen").len(),
			10,
			"title words still match"
		);

		// The control: under the English list "Wenn der Stress steigt" has no
		// stop word to split at, so the language is what found "Stress".
		let english = crate::build_index(documents()).unwrap();
		assert!(hrefs(&english, "Stress").is_empty());
	}

	/// A German page's nouns that are English stop words are searchable under
	/// German, and an English page keeps "MIT", a German stop word.
	#[test]
	fn each_language_keeps_its_own_words() {
		let index = crate::build_index_with_config(
			vec![page(
				"/brief",
				"Post",
				"Schreiben Sie uns einen Brief. Am See liegt die Last.",
			)],
			&german(),
		)
		.unwrap();
		for word in ["Brief", "See", "Last"] {
			assert_eq!(hrefs(&index, word), ["/brief"], "{word}");
		}
		let index = crate::build_index(vec![page(
			"/license",
			"Terms",
			"The code ships under the MIT license.",
		)])
		.unwrap();
		assert_eq!(hrefs(&index, "MIT"), ["/license"]);
	}

	/// A keyword keeps no punctuation, a contraction still matches its stop
	/// word, and a compound with a hyphen or a full stop stays whole.
	#[test]
	fn clauses_keep_words_whole_and_keywords_clean() {
		let index = crate::build_index(vec![page(
			"/notes",
			"Notes",
			"It doesn't work. Then node.js runs; \"quoted\" words follow. E-Mail-Beratung helps. \
			 'Single' quotes are fine.",
		)])
		.unwrap();
		assert!(hrefs(&index, "doesn").is_empty(), "no contraction fragment");
		assert_eq!(hrefs(&index, "node.js"), ["/notes"]);
		assert_eq!(hrefs(&index, "quoted"), ["/notes"]);
		assert_eq!(hrefs(&index, "E-Mail-Beratung"), ["/notes"]);
		assert_eq!(
			hrefs(&index, "single"),
			["/notes"],
			"no quote before the keyword"
		);
	}

	/// Clauses split at sentence and clause punctuation and at tokens with no
	/// letter, never inside a word; one- and two-letter abbreviations go.
	#[test]
	fn clauses_split_at_boundaries_only() {
		let cases: [(&str, &[&str]); 6] = [
			(
				"a b, word. 1.5 node.js; d (e) f\ng – h",
				&["a b", "word", "1.5 node.js", "d", "e", "f g", "h"],
			),
			(
				"Angebote\n- Achtsamkeit üben\n- Coaching\n## Stress im Alltag\n| Spalte | Wert |",
				&[
					"Angebote",
					"Achtsamkeit üben",
					"Coaching",
					"Stress im Alltag",
					"Spalte",
					"Wert",
				],
			),
			(
				"Wir nutzen z. B. Atemübungen, d. h. ruhige Momente. Dr. Müller hilft.",
				&[
					"Wir nutzen",
					"Atemübungen",
					"ruhige Momente",
					"Dr",
					"Müller hilft",
				],
			),
			(
				"It doesn’t work. ‹und› dann ‚oder‘ eben. 'Single' C++ and C#.",
				&[
					"It doesn't work",
					"und",
					"dann",
					"oder",
					"eben",
					"Single C++ and C#",
				],
			),
			(
				"Use tools, e.g., hammers. Also i.e.: nails. Kinder- und Jugendhilfe",
				&[
					"Use tools",
					"e.g",
					"hammers",
					"Also i.e",
					"nails",
					"Kinder und Jugendhilfe",
				],
			),
			(
				"one\r\ntwo\r\n\r\nthree und/oder vier\u{2029}fünf. CI/CD for user(s) (see U.K.).",
				&[
					"one two",
					"three und/oder vier",
					"fünf",
					"CI/CD for user(s)",
					"see U.K",
				],
			),
		];
		for (text, expected) in cases {
			assert_eq!(crate::clauses(text), expected, "{text}");
		}
	}

	/// A list item, a heading and a table cell are searchable on a German page,
	/// with no two-word budget at all.
	#[test]
	fn markdown_leftovers_do_not_hide_words() {
		let config = crate::IndexConfig {
			multi_word_budget: 0,
			..german()
		};
		let index = crate::build_index_with_config(
			vec![page(
				"/angebot",
				"Angebot",
				"Angebote\n- Achtsamkeit\n- Coaching\n## Stress\n| Spalte | Wert |",
			)],
			&config,
		)
		.unwrap();
		for word in ["Achtsamkeit", "Coaching", "Stress", "Spalte", "Wert"] {
			assert_eq!(hrefs(&index, word), ["/angebot"], "{word}");
		}
	}

	/// A document's own language wins over the index's, so one index serves
	/// a site in two languages.
	#[test]
	fn each_document_can_name_its_language() {
		let mut german_page = page(
			"/de",
			"Seite",
			"Wenn der Stress steigt, melden sich Alarme.",
		);
		german_page.language = Some("de-CH".to_string());
		let index = crate::build_index(vec![
			german_page,
			page("/en", "Page", "The code ships under the MIT license."),
		])
		.unwrap();
		assert_eq!(hrefs(&index, "Stress"), ["/de"]);
		assert_eq!(hrefs(&index, "MIT"), ["/en"]);
	}

	/// An author's keywords pass no stop list; a stop word that only a quote
	/// or a full stop hid is still a stop word; a lone letter is no keyword.
	#[test]
	fn keywords_are_clean() {
		let mut tagged = page("/tagged", "Lizenz", "Der Code steht frei.");
		tagged.keywords = Some(vec!["MIT".to_string(), "Über".to_string()]);
		let index = crate::build_index_with_config(
			vec![
				tagged,
				page("/quote", "Zitat", "Er sagt: „Ich weiß es nicht.“ Plan B."),
			],
			&german(),
		)
		.unwrap();
		assert_eq!(hrefs(&index, "MIT"), ["/tagged"]);
		assert_eq!(hrefs(&index, "Über"), ["/tagged"]);
		assert!(
			hrefs(&index, "nicht").is_empty(),
			"a stop word behind a quote"
		);
		assert!(hrefs(&index, "b").is_empty(), "no one-letter keyword");
	}

	/// Regressions the review of the second version found against main: a
	/// sentence-final short word, `C#` and `C++` in a body, a title made of
	/// stop words, an empty document language, and one-letter author keywords.
	#[test]
	fn short_words_and_function_word_titles_stay_findable() {
		let mut tagged = page("/vs", "Editor", "Ein Werkzeug.");
		tagged.keywords = Some(vec!["vs".to_string(), "Über".to_string()]);
		let english = |href: &str, title: &str, body: &str| crate::Document {
			language: Some("en".to_string()),
			..page(href, title, body)
		};
		let mut unset = page(
			"/unset",
			"Leer",
			"Wenn der Stress steigt, melden sich Alarme.",
		);
		unset.language = Some(String::new());
		let index = crate::build_index_with_config(
			vec![
				english("/js", "Skripte", "Read the FAQ. Use JS."),
				english(
					"/cs",
					"Sprachen",
					"C# is great. We also like C++ for speed.",
				),
				page("/uns", "Über uns", "Wir sind ein kleines Team."),
				page("/ki", "Werkzeuge", "Wir arbeiten mit KI."),
				tagged,
				unset,
			],
			&german(),
		)
		.unwrap();
		assert_eq!(hrefs(&index, "KI"), ["/ki"]);
		assert_eq!(hrefs(&index, "JS"), ["/js"]);
		assert_eq!(hrefs(&index, "C#")[0], "/cs");
		assert_eq!(hrefs(&index, "C++")[0], "/cs");
		assert_eq!(hrefs(&index, "Über uns")[0], "/uns");
		assert_eq!(
			hrefs(&index, "Stress"),
			["/unset"],
			"an empty language is unset"
		);
		assert_eq!(hrefs(&index, "Über")[0], "/vs", "an author keyword");
		assert!(
			!hrefs(&index, "vs").contains(&"/vs".to_string()),
			"an English stop word in the keywords, dropped as on main"
		);
	}

	/// The tie-break's reading order covers every candidate RAKE returns, so a
	/// change in how the rake crate splits phrases fails here rather than
	/// silently reordering ties.
	#[test]
	fn phrase_order_covers_every_rake_candidate() {
		let body = "Wenn der Stress steigt, melden sich die Alarme. Achtsamkeit hilft, \
		            den Wendepunkt früh zu erkennen. Im Coaching lösen wir Blockaden.";
		let words = include_str!("../german.stop")
			.lines()
			.filter(|line| !line.is_empty() && !line.starts_with('#'))
			.map(str::to_lowercase)
			.collect::<std::collections::HashSet<_>>();
		let fragments = crate::clauses(body);
		let order = crate::phrase_order(&fragments, &words);
		let rake = rake::Rake::new(rake::StopWords::from(words));
		let candidates = rake.run_fragments(fragments.iter().map(String::as_str));
		assert!(!candidates.is_empty());
		for candidate in candidates {
			assert!(
				order.contains_key(&candidate.keyword),
				"{}",
				candidate.keyword
			);
		}
	}

	/// Words the query side keeps whole are indexed whole: a slash compound, a
	/// bracketed plural, a URL, a dotted initialism and a file extension.
	#[test]
	fn compound_words_stay_whole() {
		let index = crate::build_index(vec![page(
			"/ci",
			"Pipelines",
			"Set up CI/CD here. Notify the user(s) here. See https://example.com/docs. \
			 Prices differ in the U.K. today. Files end in .js today.",
		)])
		.unwrap();
		for query in [
			"CI/CD",
			"user(s)",
			"https://example.com/docs",
			"U.K.",
			".js",
		] {
			assert_eq!(hrefs(&index, query), ["/ci"], "{query}");
		}
	}

	/// Where an author wraps a paragraph does not change the clauses.
	#[test]
	fn soft_wraps_do_not_change_the_clauses() {
		assert_eq!(
			crate::clauses("Choose which capabilities\nare active for the plugin\ntoday."),
			crate::clauses("Choose which capabilities are active for the plugin today.")
		);
	}

	/// The tie-break order covers RAKE's candidates under the English list too,
	/// the path every existing index takes.
	#[test]
	fn phrase_order_covers_english_candidates() {
		let body = "It doesn’t work. Then node.js runs; \"quoted\" words follow. \
		            Set up CI/CD for user(s) (see U.K.). Files end in .js today.";
		let words = include_str!("../english.stop")
			.lines()
			.filter(|line| !line.is_empty() && !line.starts_with('#'))
			.map(str::to_lowercase)
			.collect::<std::collections::HashSet<_>>();
		let fragments = crate::clauses(body);
		let order = crate::phrase_order(&fragments, &words);
		let rake = rake::Rake::new(rake::StopWords::from(words));
		let candidates = rake.run_fragments(fragments.iter().map(String::as_str));
		assert!(!candidates.is_empty());
		for candidate in candidates {
			assert!(
				order.contains_key(&candidate.keyword),
				"{}",
				candidate.keyword
			);
		}
	}

	/// A title of stop words keeps only words of three letters or more, so
	/// "About Us" does not answer a query for "JS" one edit away.
	#[test]
	fn a_stop_word_title_keeps_no_short_words() {
		let index = crate::build_index(vec![
			page("/about", "About Us", "We are a small team."),
			page("/js", "Scripting", "Write scripts in JS."),
		])
		.unwrap();
		assert_eq!(hrefs(&index, "JS"), ["/js"]);
		assert_eq!(hrefs(&index, "about")[0], "/about");
	}

	// ========================================================================
	// Keyword extraction runs on a thread pool with the `parallel` feature.
	// The merge is in document order, so these hold with and without it.
	// ========================================================================

	fn many_documents() -> Vec<Document> {
		(0..300)
			.map(|i| Document {
				title: format!("Shared topic {i}"),
				category: "docs".to_string(),
				href: format!("/page/{i}"),
				body: format!(
					"The scheduler places pod {i} on a node. Each kubelet reports status {}. \
					 Controllers reconcile the desired state and the observed state.",
					i % 7
				),
				keywords: None,
				language: None,
			})
			.collect()
	}

	#[test]
	fn an_index_of_many_documents_builds_the_same_bytes_every_time() {
		let first = build_index(many_documents()).unwrap().to_bytes().unwrap();
		for _ in 0..5 {
			assert_eq!(
				build_index(many_documents()).unwrap().to_bytes().unwrap(),
				first
			);
		}
	}

	#[test]
	fn a_keyword_lists_its_documents_in_document_order_at_equal_score() {
		let index = build_index(many_documents()).unwrap();
		let map = fst::Map::new(&index.fst).unwrap();
		let shared = map.get("shared").expect("a title word is a keyword") as usize;
		let documents: Vec<usize> = index.keyword_to_documents[shared]
			.iter()
			.map(|posting| posting.document)
			.collect();
		assert_eq!(documents, (0..300).collect::<Vec<_>>());
	}

	#[cfg(feature = "parallel")]
	#[test]
	fn the_index_is_the_same_on_one_thread_and_on_many() {
		let on = |threads: usize| {
			rayon::ThreadPoolBuilder::new()
				.num_threads(threads)
				.build()
				.unwrap()
				.install(|| build_index(many_documents()).unwrap().to_bytes().unwrap())
		};
		assert_eq!(on(1), on(8));
	}

	#[test]
	fn documents_that_share_an_href_keep_their_own_entries() {
		let doc = |title: &str| Document {
			title: title.to_string(),
			category: "docs".to_string(),
			href: "/same".to_string(),
			body: String::new(),
			keywords: None,
			language: None,
		};
		let index = build_index(vec![doc("Alpha"), doc("Bravo")]).unwrap();
		let map = fst::Map::new(&index.fst).unwrap();
		let entries = |word: &str| index.keyword_to_documents[map.get(word).unwrap() as usize].clone();
		assert_eq!(entries("alpha"), vec![Posting::new(0, 90, 0, Place::Title)]);
		assert_eq!(entries("bravo"), vec![Posting::new(1, 90, 0, Place::Title)]);
	}

	/// FNV-1a, a hash with a fixed definition, so a committed value holds
	/// across Rust versions.
	fn fnv1a(bytes: &[u8]) -> u64 {
		bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
			(hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
		})
	}

	// The bytes of the index in the format with the counts and the lengths.
	// The extraction on a thread pool builds the same bytes.
	//
	// The value depends on the pointer width of the machine that builds the
	// index. `fsst-rs` selects its training sample with a 64-bit number that
	// it reduces to the pointer width, so a 32-bit target, as WebAssembly,
	// selects other lines and trains another dictionary. Each index is
	// correct, and each target reads the index of the other: the index
	// carries its dictionary. A site builds its index on its host, so the
	// 64-bit value is the one that a release ships.
	#[cfg(target_pointer_width = "64")]
	const GOLDEN: (usize, u64) = (34881, 14403891806542806480);
	#[cfg(target_pointer_width = "32")]
	const GOLDEN: (usize, u64) = (35214, 9992158203435289163);

	/// CI runs this with and without the `parallel` feature, so both builds
	/// must produce these bytes. A change to the extraction that changes the
	/// index on purpose updates the values here: run the test on a 64-bit
	/// host and on a 32-bit target (see `scripts/wasi-test-runner.mjs`).
	#[test]
	fn the_index_bytes_match_the_committed_hash() {
		let bytes = build_index(many_documents()).unwrap().to_bytes().unwrap();
		assert_eq!((bytes.len(), fnv1a(&bytes)), GOLDEN);
	}

	// ========================================================================
	// The order of the results
	// ========================================================================

	/// An entry as the index builds it for a `(document, stored score)`
	/// pair: one occurrence in the body, and the place that the score tells.
	fn posting((document, stored): (usize, u8)) -> Posting {
		let place = match stored {
			100.. => Place::Explicit,
			90.. => Place::Title,
			_ => Place::Body,
		};
		Posting::new(document, stored, 1, place)
	}

	/// An index of `documents` documents with the hrefs `/0`, `/1`, and so
	/// on, where each entry of `keywords` gives a keyword and its
	/// `(document, stored score)` pairs. Each document has 10 words.
	fn ranking_index(documents: usize, keywords: &[(&str, &[(usize, u8)])]) -> Index {
		let mut strings: Vec<String> = Vec::new();
		for document in 0..documents {
			strings.push(format!("Document {document}"));
			strings.push("Docs".to_string());
			strings.push(format!("/{document}"));
			strings.push(String::new());
		}
		let mut keywords: Vec<(&str, &[(usize, u8)])> = keywords.to_vec();
		keywords.sort_by_key(|(keyword, _)| *keyword);
		let mut fst_builder = fst::MapBuilder::memory();
		let mut keyword_to_documents = Vec::new();
		for (position, (keyword, entries)) in keywords.iter().enumerate() {
			fst_builder.insert(keyword, position as u64).unwrap();
			keyword_to_documents.push(entries.iter().map(|entry| posting(*entry)).collect());
		}
		Index {
			fst: fst_builder.into_inner().unwrap(),
			document_strings: FsstStrVec::from_strings(&strings),
			keyword_to_documents,
			document_lengths: vec![10; documents],
		}
	}

	/// The sum of a document had one byte and stopped at 255. Three title
	/// words reached it, and so did four, and the position in the index
	/// then decided the order.
	#[test]
	fn a_score_has_no_upper_limit() {
		let index = ranking_index(
			2,
			&[
				("alpha", &[(0, 90), (1, 90)]),
				("bravo", &[(0, 90), (1, 90)]),
				("charlie", &[(0, 90), (1, 90)]),
				("delta", &[(1, 90)]),
			],
		);
		let results = crate::search_scored(&index, "alpha bravo charlie delta", 10).unwrap();
		assert_eq!(results[0].document.href, "/1", "four words beat three");
		assert_eq!(results[0].matched_terms, 4);
		assert_eq!(results[1].matched_terms, 3);
		assert!(results[0].score > results[1].score);
	}

	/// A document counted each keyword that a term matched. A short term
	/// starts many keywords, so a document with many of them won against a
	/// document with the word itself.
	#[test]
	fn a_term_counts_once_for_a_document() {
		let index = ranking_index(
			2,
			&[
				("save", &[(1, 4)]),
				("saved", &[(0, 4)]),
				("saves", &[(0, 4)]),
				("saving", &[(0, 4)]),
				("savings", &[(0, 4)]),
			],
		);
		assert_eq!(hrefs(&index, "save"), ["/1", "/0"]);
	}

	/// A term of two characters matched each keyword one edit away: `ms`
	/// found `js`. It matches now only a keyword that starts with it.
	#[test]
	fn a_short_term_matches_no_keyword_one_edit_away() {
		let index = ranking_index(
			3,
			&[("js", &[(0, 90)]), ("ms", &[(1, 4)]), ("msg", &[(2, 4)])],
		);
		assert_eq!(hrefs(&index, "ms"), ["/1", "/2"]);
		// A term of three characters accepts one edit: `msx` is one edit
		// from `ms` and from `msg`, and two edits from `js`.
		assert_eq!(hrefs(&index, "msx"), ["/1", "/2"]);
	}

	/// A term of many documents and a term of one document counted the
	/// same. With equal stored scores, the document of the rare term wins.
	#[test]
	fn a_rare_term_counts_more_than_a_frequent_term() {
		let frequent: Vec<(usize, u8)> = (0..40).map(|document| (document, 4)).collect();
		let mut also_frequent = frequent.clone();
		also_frequent.retain(|(document, _)| *document != 7);
		let index = ranking_index(
			40,
			&[
				("guide", &also_frequent),
				("page", &frequent),
				("wasmtime", &[(7, 4)]),
			],
		);
		// Document 7 matches `page` and `wasmtime`. Each other document
		// matches `page` and `guide`. All match two terms of three.
		let results = crate::search_scored(&index, "page guide wasmtime", 3).unwrap();
		assert_eq!(results[0].document.href, "/7");
		assert_eq!(results[0].matched_terms, results[1].matched_terms);
	}

	/// A document that matched one term with a high score won against a
	/// document that matched each term of the query.
	#[test]
	fn the_number_of_matched_terms_comes_first() {
		let index = ranking_index(
			2,
			&[
				("admin", &[(0, 100)]),
				("budget", &[(1, 2)]),
				("save", &[(1, 2)]),
			],
		);
		// The full query is a term too, and no keyword matches it.
		let results = crate::search_scored(&index, "admin save budget", 10).unwrap();
		assert_eq!(results[0].document.href, "/1");
		assert_eq!(results[0].matched_terms, 2);
		assert_eq!(results[1].document.href, "/0");
		assert_eq!(results[1].matched_terms, 1);
		assert!(
			results[1].score > results[0].score,
			"the score alone would turn the order"
		);
	}

	/// An exact match counts more than a prefix, a prefix of a short keyword
	/// more than a prefix of a long one, and each prefix more than an edit.
	#[test]
	fn an_exact_match_beats_a_prefix_and_an_edit() {
		let index = ranking_index(
			4,
			&[
				("render", &[(2, 4)]),
				("rendering", &[(0, 4)]),
				("renders", &[(1, 4)]),
				("vender", &[(3, 4)]),
			],
		);
		assert_eq!(hrefs(&index, "render"), ["/2", "/1", "/0", "/3"]);
	}

	/// `search` gives the documents of `search_scored` in the same order,
	/// and a score is the same for each run.
	#[test]
	fn search_and_search_scored_agree() {
		let index = build_index(many_documents()).unwrap();
		for query in ["document", "search engine", "rust wasm index", "c#"] {
			let scored = crate::search_scored(&index, query, 10).unwrap();
			let plain: Vec<String> = search(&index, query, 10)
				.unwrap()
				.into_iter()
				.map(|document| document.href)
				.collect();
			let from_scored: Vec<String> = scored.iter().map(|hit| hit.document.href.clone()).collect();
			assert_eq!(plain, from_scored, "{query}");
			let again = crate::search_scored(&index, query, 10).unwrap();
			let scores = |hits: &[crate::ScoredDocument]| -> Vec<(usize, u32)> {
				hits
					.iter()
					.map(|hit| (hit.matched_terms, hit.score.to_bits()))
					.collect()
			};
			assert_eq!(scores(&scored), scores(&again), "{query}");
			for pair in scored.windows(2) {
				assert!(
					pair[0].matched_terms > pair[1].matched_terms
						|| (pair[0].matched_terms == pair[1].matched_terms && pair[0].score >= pair[1].score),
					"{query}: the results are in order"
				);
			}
		}
	}

	/// A short word of a question starts many keywords: `do` starts `docs`,
	/// and `i` starts `index`. Those matches counted as matched terms, so a
	/// page with such keywords came before the page on the topic.
	#[test]
	fn a_weak_match_adds_to_the_score_and_not_to_the_matched_terms() {
		let index = ranking_index(
			2,
			&[
				("docs", &[(0, 90)]),
				("enabled", &[(0, 90)]),
				("hot", &[(0, 4), (1, 4)]),
				("index", &[(0, 90)]),
				("reload", &[(1, 4)]),
				("theme", &[(0, 90)]),
			],
		);
		let results = crate::search_scored(&index, "do I enable the hot reload", 10).unwrap();
		// Document 0: `hot`, and `enable` with the short ending of
		// `enabled`. `do`, `i`, and `the` start its other keywords.
		// Document 1: `hot` and `reload`.
		assert_eq!(results[0].matched_terms, 2);
		assert_eq!(results[1].matched_terms, 2);
		assert_eq!(
			results[0].document.href, "/0",
			"the weak matches add to the score"
		);

		let results = crate::search_scored(&index, "do I the hot reload", 10).unwrap();
		assert_eq!(
			results[0].document.href, "/1",
			"two terms, against one term"
		);
		assert_eq!(results[0].matched_terms, 2);
		assert_eq!(results[1].matched_terms, 1);
		assert!(results[1].score > results[0].score);
	}

	/// A term of three characters is one edit from many words: `how` from
	/// `hot`. Such a match is not a close match. A term of four characters
	/// with one wrong letter is.
	#[test]
	fn an_edit_of_a_short_term_is_not_a_close_match() {
		let index = ranking_index(2, &[("hot", &[(0, 4)]), ("template", &[(1, 4)])]);
		let results = crate::search_scored(&index, "how", 10).unwrap();
		assert_eq!(
			results[0].document.href, "/0",
			"the document is still found"
		);
		assert_eq!(results[0].matched_terms, 0);
		let results = crate::search_scored(&index, "templete", 10).unwrap();
		assert_eq!(results[0].document.href, "/1");
		assert_eq!(results[0].matched_terms, 1);
	}

	// ========================================================================
	// The format of the index
	// ========================================================================

	/// The index before the counts: no mark, and an entry of two values.
	#[derive(serde::Serialize, serde::Deserialize)]
	struct FirstFormat {
		fst: Vec<u8>,
		document_strings: FsstStrVec,
		keyword_to_documents: Vec<Vec<(usize, u8)>>,
	}

	/// A site can have an index of one version and a search of another: an
	/// old file from a cache, or a new file with an old program. Each side
	/// must stop, not search in bytes that it reads wrongly.
	#[test]
	fn the_two_formats_of_the_index_refuse_each_other() {
		for documents in [many_documents(), vec![page("/one", "One", "A short body.")]] {
			let index = build_index(documents).unwrap();
			let new_bytes = index.to_bytes().unwrap();
			assert!(Index::from_bytes(&new_bytes).is_ok());
			assert!(
				postcard::from_bytes::<FirstFormat>(&new_bytes).is_err(),
				"a decoder of the first format stops at the mark"
			);

			let old_bytes = postcard::to_allocvec(&FirstFormat {
				fst: index.fst.clone(),
				document_strings: index.document_strings.clone(),
				keyword_to_documents: index
					.keyword_to_documents
					.iter()
					.map(|entries| entries.iter().map(|e| (e.document, e.stored)).collect())
					.collect(),
			})
			.unwrap();
			let error = Index::from_bytes(&old_bytes).unwrap_err().to_string();
			assert!(error.contains("another format"), "{error}");
		}
		assert!(Index::from_bytes(&[]).is_err());
		assert!(Index::from_bytes(b"not an index").is_err());
	}

	/// The index holds one length for each document. Bytes that do not are
	/// damaged, and a search in them would read a wrong length.
	#[test]
	fn an_index_without_a_length_for_each_document_is_refused() {
		let mut index = build_index(vec![page("/one", "One", "A short body.")]).unwrap();
		index.document_lengths.clear();
		let bytes = index.to_bytes().unwrap();
		let error = Index::from_bytes(&bytes).unwrap_err().to_string();
		assert!(error.contains("damaged"), "{error}");
	}

	// ========================================================================
	// The counts, the lengths, and the full-text index
	// ========================================================================

	fn entries_of(index: &Index, keyword: &str) -> Vec<Posting> {
		let map = fst::Map::new(&index.fst).unwrap();
		match map.get(keyword) {
			Some(position) => index.keyword_to_documents[position as usize].clone(),
			None => Vec::new(),
		}
	}

	fn full_text(split_names: bool) -> crate::IndexConfig {
		crate::IndexConfig {
			full_text: true,
			split_names,
			..crate::IndexConfig::default()
		}
	}

	#[test]
	fn the_index_counts_each_keyword_and_the_words_of_each_body() {
		let mut document = page(
			"/cache",
			"Cache guide",
			"The cache holds each page. A cold cache is slow. Clear the page cache with care.",
		);
		document.keywords = Some(vec!["Caching".to_string()]);
		let index = build_index(vec![document, page("/empty", "Empty", "")]).unwrap();

		assert_eq!(index.document_lengths, vec![16, 0]);
		assert_eq!(index.document_count(), 2);
		assert_eq!(
			entries_of(&index, "cache"),
			vec![Posting::new(0, 90, 3, Place::Title)],
			"a title word has the count of the body"
		);
		assert_eq!(
			entries_of(&index, "guide"),
			vec![Posting::new(0, 90, 0, Place::Title)]
		);
		assert_eq!(
			entries_of(&index, "caching"),
			vec![Posting::new(0, 100, 0, Place::Explicit)]
		);
		let page_cache = entries_of(&index, "page cache");
		assert_eq!(page_cache.len(), 1, "RAKE keeps the pair");
		assert_eq!(page_cache[0].count(), 1, "a pair has a count too");
		assert_eq!(page_cache[0].place(), Place::Body);
		assert_eq!(entries_of(&index, "page")[0].count(), 2);
	}

	/// A page of many words: the budgets keep 20 single words, and a search
	/// for another word of the body found nothing.
	#[test]
	fn a_full_text_index_holds_each_word_of_a_body() {
		let words: Vec<String> = (0..60).map(|i| format!("word{i:02} filler")).collect();
		let body = format!(
			"{}. The zebra is last, and the zebra is here.",
			words.join(". ")
		);
		let documents = || vec![page("/long", "Long page", &body)];

		let keywords = build_index(documents()).unwrap();
		assert!(entries_of(&keywords, "zebra").is_empty());

		let index = crate::build_index_with_config(documents(), &full_text(false)).unwrap();
		let zebra = entries_of(&index, "zebra");
		assert_eq!(zebra, vec![Posting::new(0, 1, 2, Place::Body)]);
		assert!(!entries_of(&index, "word59").is_empty());
		assert!(
			entries_of(&index, "the").is_empty(),
			"a stop word stays out"
		);
		assert_eq!(index.document_lengths, keywords.document_lengths);
		assert!(index.keyword_count() > keywords.keyword_count());
		assert_eq!(hrefs(&index, "zebra"), ["/long"]);
	}

	/// A reader searches for the last part of a config key, or for a file
	/// name without its path.
	#[test]
	fn a_full_text_index_can_hold_the_parts_of_a_name() {
		let documents = || {
			vec![page(
				"/config",
				"Settings",
				"Set auth.session.state_file first. Then read docs/guides/setup.md and auth.session.state_file again.",
			)]
		};
		let whole = crate::build_index_with_config(documents(), &full_text(false)).unwrap();
		assert!(!entries_of(&whole, "auth.session.state_file").is_empty());
		assert!(entries_of(&whole, "state_file").is_empty());

		let index = crate::build_index_with_config(documents(), &full_text(true)).unwrap();
		assert_eq!(entries_of(&index, "auth.session.state_file")[0].count(), 2);
		assert_eq!(entries_of(&index, "state_file")[0].count(), 2);
		assert_eq!(entries_of(&index, "session")[0].count(), 2);
		assert_eq!(entries_of(&index, "setup.md")[0].count(), 1);
		assert_eq!(entries_of(&index, "setup")[0].count(), 1);
		assert_eq!(entries_of(&index, "guides")[0].count(), 1);
		assert!(
			entries_of(&index, "state").is_empty(),
			"an underscore does not divide a name"
		);
		assert_eq!(
			index.document_lengths, whole.document_lengths,
			"a part of a name is not one more word of the body"
		);

		// The option does nothing without a full-text index: the count of
		// `setup` does not read the part of the path.
		let documents = || {
			vec![page(
				"/setup",
				"Setup",
				"Run the setup first. Then read docs/setup.md.",
			)]
		};
		let keywords = crate::build_index_with_config(
			documents(),
			&crate::IndexConfig {
				split_names: true,
				..crate::IndexConfig::default()
			},
		)
		.unwrap();
		let plain = build_index(documents()).unwrap();
		assert_eq!(entries_of(&plain, "setup")[0].count(), 1);
		assert_eq!(keywords.to_bytes().unwrap(), plain.to_bytes().unwrap());
	}

	// ========================================================================
	// The BM25 order
	// ========================================================================

	use crate::Ranking;

	/// An index with the hrefs `/0`, `/1`, and so on, where `lengths` gives
	/// the words of each document, and each entry of `keywords` gives a
	/// keyword and its `(document, count, place)` values.
	fn counted_index(lengths: &[u32], keywords: &[(&str, &[(usize, u32, Place)])]) -> Index {
		let stored = |place| match place {
			Place::Explicit => 100,
			Place::Title => 90,
			Place::Body => 4,
		};
		let mut index = ranking_index(lengths.len(), &[]);
		let mut keywords = keywords.to_vec();
		keywords.sort_by_key(|(keyword, _)| *keyword);
		let mut fst_builder = fst::MapBuilder::memory();
		for (position, (keyword, entries)) in keywords.iter().enumerate() {
			fst_builder.insert(keyword, position as u64).unwrap();
			index.keyword_to_documents.push(
				entries
					.iter()
					.map(|(document, count, place)| Posting::new(*document, stored(*place), *count, *place))
					.collect(),
			);
		}
		index.fst = fst_builder.into_inner().unwrap();
		index.document_lengths = lengths.to_vec();
		index
	}

	fn bm25(index: &Index, query: &str) -> Vec<String> {
		crate::search_ranked(index, query, 20, Ranking::Bm25)
			.unwrap()
			.into_iter()
			.map(|hit| hit.document.href)
			.collect()
	}

	/// The numbers of the score are integers, so that a browser and a
	/// server give the same order. These values hold on each target.
	#[test]
	fn the_bm25_numbers_are_exact_integers() {
		assert_eq!(crate::log2_fixed(1 << 32), 0);
		assert_eq!(crate::log2_fixed(2 << 32), 1 << 16);
		assert_eq!(crate::log2_fixed(3 << 32), 103_872, "1.58496 of 65536");
		assert_eq!(crate::log2_fixed(1000 << 32), 653_117, "9.96578 of 65536");
		assert_eq!(crate::log2_fixed(0), 0, "below 1 reads as 1");

		assert_eq!(crate::length_ratio(100, 1000, 10), 1024, "the mean length");
		assert_eq!(crate::length_ratio(50, 1000, 10), 512);
		assert_eq!(crate::length_ratio(0, 0, 0), 0);

		// One occurrence at the mean length is 1, apart from the rounding.
		let one = crate::bm25_value(1, 1024);
		assert_eq!(one, 65_559);
		assert_eq!(crate::bm25_value(0, 1024), 1 << 16, "no count is one match");
		assert!(crate::bm25_value(2, 1024) > one);
		assert!(crate::bm25_value(1, 512) > one, "a short document");
		assert!(crate::bm25_value(1, 4096) < one, "a long document");
		assert!(crate::bm25_value(u64::MAX, 1024) <= 22 * (1 << 16) / 10);
		assert!(crate::bm25_value(1, u64::from(u32::MAX) << 14) < one);

		assert_eq!(crate::bm25_term_weight(4, 1), 113_833, "log2 of 10 / 3");
		assert!(crate::bm25_term_weight(4, 4) > 0);
		assert!(crate::bm25_term_weight(usize::MAX, 1) > crate::bm25_term_weight(1 << 20, 1));
		assert_eq!(crate::bm25_term_weight(0, 0), crate::bm25_term_weight(1, 1));
	}

	#[test]
	fn a_higher_count_and_a_shorter_document_come_first() {
		let index = counted_index(
			&[100, 100, 20, 100],
			&[
				("cache", &[(0, 1, Place::Body), (1, 5, Place::Body)]),
				("render", &[(2, 2, Place::Body), (3, 2, Place::Body)]),
			],
		);
		assert_eq!(bm25(&index, "cache"), ["/1", "/0"]);
		assert_eq!(bm25(&index, "render"), ["/2", "/3"]);
		// The order of the keyword ranking does not read the counts.
		assert_eq!(hrefs(&index, "cache"), ["/0", "/1"]);
	}

	/// A title word counts more than a word in passing, and an explicit
	/// keyword more than a title word: the author selected it.
	#[test]
	fn an_explicit_keyword_beats_a_title_word_and_a_title_word_a_body_word() {
		let index = counted_index(
			&[50, 50, 50],
			&[(
				"deploy",
				&[
					(0, 2, Place::Body),
					(1, 0, Place::Title),
					(2, 0, Place::Explicit),
				],
			)],
		);
		assert_eq!(bm25(&index, "deploy"), ["/2", "/1", "/0"]);
	}

	/// A place does not win against each count: the page that is on the
	/// topic through its full body comes before a page with the word in
	/// its title and nowhere else.
	#[test]
	fn many_occurrences_beat_a_title_word() {
		let index = counted_index(
			&[50, 50],
			&[("deploy", &[(0, 0, Place::Title), (1, 12, Place::Body)])],
		);
		assert_eq!(bm25(&index, "deploy"), ["/1", "/0"]);
	}

	#[test]
	fn a_term_of_few_documents_counts_more() {
		let index = counted_index(
			&[50, 50, 50, 50],
			&[
				(
					"common",
					&[
						(0, 3, Place::Body),
						(2, 1, Place::Body),
						(3, 1, Place::Body),
					],
				),
				("rare", &[(1, 1, Place::Body)]),
			],
		);
		assert_eq!(bm25(&index, "common rare")[..2], ["/1", "/0"]);
	}

	/// The number of closely matched terms is not a key of this order. One
	/// rare word that a page holds many times counts more than two words
	/// that almost each page holds.
	#[test]
	fn bm25_has_no_key_for_the_matched_terms() {
		let most = |skip: usize| -> Vec<(usize, u32, Place)> {
			(1..10)
				.filter(|document| *document != skip)
				.map(|document| (document, 1, Place::Body))
				.collect()
		};
		let (beta, gamma) = (most(8), most(9));
		let index = counted_index(
			&[50; 10],
			&[
				("alpha", &[(0, 8, Place::Body)]),
				("beta", &beta),
				("gamma", &gamma),
			],
		);
		let results = crate::search_ranked(&index, "alpha beta gamma", 10, Ranking::Bm25).unwrap();
		assert_eq!(results[0].document.href, "/0");
		assert_eq!(results[0].matched_terms, 1);
		assert_eq!(results[1].matched_terms, 2);

		let results =
			crate::search_ranked(&index, "alpha beta gamma", 10, Ranking::MatchedTerms).unwrap();
		assert_eq!(results[0].document.href, "/1");
		assert_eq!(results[0].matched_terms, 2);
	}

	/// The case of `the_number_of_matched_terms_comes_first`, with no key
	/// for the matched terms: the page that holds each word of the query
	/// still comes before the page with one explicit keyword.
	#[test]
	fn bm25_puts_each_word_of_the_query_before_one_strong_keyword() {
		let index = ranking_index(
			2,
			&[
				("admin", &[(0, 100)]),
				("budget", &[(1, 2)]),
				("save", &[(1, 2)]),
			],
		);
		let results = crate::search_ranked(&index, "admin save budget", 10, Ranking::Bm25).unwrap();
		assert_eq!(results[0].document.href, "/1");
		assert_eq!(results[0].matched_terms, 2);
		assert_eq!(results[1].document.href, "/0");
		assert_eq!(results[1].matched_terms, 1);
		assert!(
			results[0].score > results[1].score,
			"the score gives the order"
		);
	}

	/// The case of `a_weak_match_adds_to_the_score_and_not_to_the_matched_terms`:
	/// the short words of a question start the keywords of a page that is
	/// not on the topic. A match that is not close counts for a quarter, so
	/// the page on `hot` and `reload` comes first.
	#[test]
	fn bm25_puts_the_topic_before_the_weak_matches_of_a_question() {
		let index = ranking_index(
			2,
			&[
				("docs", &[(0, 90)]),
				("enabled", &[(0, 90)]),
				("hot", &[(0, 4), (1, 4)]),
				("index", &[(0, 90)]),
				("reload", &[(1, 4)]),
				("theme", &[(0, 90)]),
			],
		);
		assert_eq!(bm25(&index, "do I the hot reload")[0], "/1");
		// With `enable`, document 0 has a close match in its title too.
		assert_eq!(bm25(&index, "do I enable the hot reload")[0], "/0");
	}

	/// The checks of `short_words_and_function_word_titles_stay_findable`
	/// that an order can change.
	#[test]
	fn bm25_finds_an_author_keyword_before_a_title_word() {
		let mut tagged = page("/vs", "Editor", "Ein Werkzeug.");
		tagged.keywords = Some(vec!["vs".to_string(), "Über".to_string()]);
		let index = crate::build_index_with_config(
			vec![
				page("/uns", "Über uns", "Wir sind ein kleines Team."),
				page("/ki", "Werkzeuge", "Wir arbeiten mit KI."),
				tagged,
			],
			&german(),
		)
		.unwrap();
		assert_eq!(bm25(&index, "Über")[0], "/vs", "an author keyword");
		assert_eq!(bm25(&index, "Über uns")[0], "/uns");
		assert_eq!(bm25(&index, "KI"), ["/ki"]);
	}

	/// The two rankings find the same documents. Only the order differs.
	#[test]
	fn the_two_rankings_find_the_same_documents() {
		let index = crate::build_index_with_config(many_documents(), &full_text(true)).unwrap();
		for query in [
			"scheduler",
			"pod 7",
			"kubelet status",
			"contrllers",
			"sched",
		] {
			let mut keyword: Vec<String> =
				crate::search_ranked(&index, query, 1000, Ranking::MatchedTerms)
					.unwrap()
					.into_iter()
					.map(|hit| hit.document.href)
					.collect();
			let mut counted = crate::search_ranked(&index, query, 1000, Ranking::Bm25)
				.unwrap()
				.into_iter()
				.map(|hit| hit.document.href)
				.collect::<Vec<_>>();
			assert!(!keyword.is_empty(), "{query}");
			keyword.sort();
			counted.sort();
			assert_eq!(keyword, counted, "{query}");
		}
	}

	/// The full score of a search, to the last bit: a browser must give
	/// the same numbers as a server.
	#[test]
	fn the_bm25_scores_are_the_same_on_each_target() {
		let index = crate::build_index_with_config(many_documents(), &full_text(true)).unwrap();
		let results =
			crate::search_ranked(&index, "the scheduler places pod 7", 5, Ranking::Bm25).unwrap();
		let scores: Vec<(String, u32)> = results
			.into_iter()
			.map(|hit| (hit.document.href, hit.score.to_bits()))
			.collect();
		let expected: Vec<(String, u32)> = SCORES
			.iter()
			.map(|(href, bits)| (href.to_string(), *bits))
			.collect();
		assert_eq!(scores, expected);
	}

	const SCORES: [(&str, u32); 5] = [
		("/page/7", 1_090_475_402),
		("/page/70", 1_067_473_980),
		("/page/71", 1_067_473_980),
		("/page/72", 1_067_473_980),
		("/page/73", 1_067_473_980),
	];
}
