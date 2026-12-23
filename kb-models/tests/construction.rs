//! Construction from a `ResolvedModel`, model files and Matryoshka (C07 to C10, F-C1,
//! F-C12), with the test models.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use common::*;
use kb_core::{
    CancellationToken, Embedder, Error, ModelRole, Reranker, ResolvedModel, TokenCounter,
};
use kb_models::{OnnxEmbedder, OnnxReranker};

fn model_error(result: Result<impl std::fmt::Debug, Error>) -> String {
    match result {
        Err(Error::Model(message)) => message,
        other => panic!("expected Error::Model, got {other:?}"),
    }
}

fn embedder_in(dir: &Path) -> kb_core::Result<OnnxEmbedder> {
    OnnxEmbedder::with_format(&tiny_embedding_model(dir, 768), 2, gemma_format())
}

/// Every absolute form of the folder works (C07).
#[tokio::test]
async fn the_folder_may_be_given_in_any_absolute_form() {
    let temp = temp_dir();
    let dir = temp.path().join("Modell Ordner mit Leerzeichen");
    std::fs::create_dir(&dir).unwrap();
    copy_model("tiny-embedding", &dir);
    let plain = dir.to_string_lossy().into_owned();
    let lower = {
        let mut chars: Vec<char> = plain.chars().collect();
        chars[0] = chars[0].to_ascii_lowercase();
        chars.into_iter().collect::<String>()
    };
    let mut forms = vec![plain.clone(), plain.replace('\\', "/"), lower];
    // A trailing backslash and the verbatim prefix are Windows spellings; elsewhere
    // they are part of a name or make the path relative.
    if cfg!(windows) {
        forms.push(format!("{plain}\\"));
        forms.push(format!("\\\\?\\{plain}"));
    }
    let reference = embedder_in(&dir)
        .unwrap()
        .embed_query("Würde")
        .await
        .unwrap();
    for form in forms {
        let embedder = embedder_in(Path::new(&form)).unwrap_or_else(|e| panic!("{form}: {e}"));
        let vector = embedder.embed_query("Würde").await.unwrap();
        assert_eq!(vector, reference, "{form}");
    }
}

/// The spellings of the folder on macOS (C07-mac): `/`, spaces, a trailing `/`, `.`
/// and `..`, an umlaut in NFD although the folder was created in NFC. APFS treats
/// both normal forms as the same name.
#[cfg(target_os = "macos")]
#[tokio::test]
async fn the_folder_may_be_given_in_the_spellings_of_macos() {
    let temp = temp_dir();
    let parent = temp.path().join("Prüf Ordner");
    let dir = parent.join("Modell Ordner");
    std::fs::create_dir_all(&dir).unwrap();
    copy_model("tiny-embedding", &dir);
    let plain = dir.to_string_lossy().into_owned();
    assert!(plain.contains("Pr\u{fc}f"), "created in NFC: {plain}");
    let forms = [
        plain.clone(),
        format!("{plain}/"),
        format!("{plain}//"),
        format!("{}/./Modell Ordner", parent.display()),
        format!("{}/Modell Ordner/../Modell Ordner/.", parent.display()),
        plain.replace("Pr\u{fc}f", "Pru\u{308}f"),
    ];
    let reference = embedder_in(&dir)
        .unwrap()
        .embed_query("Würde")
        .await
        .unwrap();
    for form in forms {
        let embedder = embedder_in(Path::new(&form)).unwrap_or_else(|e| panic!("{form}: {e}"));
        let vector = embedder.embed_query("Würde").await.unwrap();
        assert_eq!(vector, reference, "{form}");
    }
    // The Windows spellings are relative paths here.
    for form in [format!("\\\\?\\{plain}"), r"C:\Modelle".to_owned()] {
        let result = embedder_in(Path::new(&form));
        assert!(
            matches!(result, Err(Error::InvalidInput(_))),
            "{form}: {result:?}"
        );
    }
}

#[test]
fn a_relative_folder_is_invalid_input() {
    for dir in [
        "testdata/models/tiny-embedding",
        "tiny-embedding",
        "\\tiny-embedding",
    ] {
        let result = embedder_in(Path::new(dir));
        assert!(
            matches!(result, Err(Error::InvalidInput(_))),
            "{dir}: {result:?}"
        );
        let model = tiny_reranker_model(Path::new(dir));
        let result = OnnxReranker::with_format(&model, 1, xlmr_format());
        assert!(
            matches!(result, Err(Error::InvalidInput(_))),
            "{dir}: {result:?}"
        );
    }
}

/// `space()` is id and dimension of the entry and stays the same (C07).
#[tokio::test]
async fn space_is_id_and_dimension_of_the_entry() {
    let embedder = tiny_embedder_dim(512, 1);
    let space = embedder.space();
    assert_eq!(space.model_id, "tiny-embedding");
    assert_eq!(space.dimension, 512);
    embedder.embed_query("Frage").await.unwrap();
    embedder
        .embed_documents(&sample_chunks(3), CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(embedder.space(), space);
}

#[test]
fn an_entry_with_another_role_is_invalid_input() {
    let dir = test_models().join("tiny-embedding");
    let mut model = tiny_embedding_model(&dir, 768);
    for role in [ModelRole::Reranker, ModelRole::Generator, ModelRole::Layout] {
        model.entry.role = role;
        let result = OnnxEmbedder::with_format(&model, 1, gemma_format());
        assert!(matches!(result, Err(Error::InvalidInput(_))), "{role:?}");
        let result = OnnxEmbedder::new(&model, 1);
        assert!(matches!(result, Err(Error::InvalidInput(_))), "{role:?}");
    }
    let mut model = tiny_reranker_model(&test_models().join("tiny-reranker"));
    model.entry.role = ModelRole::Embedding;
    let result = OnnxReranker::with_format(&model, 1, xlmr_format());
    assert!(matches!(result, Err(Error::InvalidInput(_))));
    let result = OnnxReranker::new(&model, 1);
    assert!(matches!(result, Err(Error::InvalidInput(_))));
}

/// An id without a row in the format table is `Error::Model` (F-C12).
#[test]
fn an_id_without_format_row_is_a_model_error() {
    let dir = test_models().join("tiny-embedding");
    let message = model_error(OnnxEmbedder::new(&tiny_embedding_model(&dir, 768), 1));
    assert!(
        message.contains("tiny-embedding") && message.contains("input format unknown"),
        "{message}"
    );
    let model = tiny_reranker_model(&test_models().join("tiny-reranker"));
    let message = model_error(OnnxReranker::new(&model, 1));
    assert!(
        message.contains("tiny-reranker") && message.contains("input format unknown"),
        "{message}"
    );
    // The fallback embedding models of models.toml have no row either.
    let mut model = tiny_embedding_model(&dir, 768);
    model.entry.id = "qwen3-embedding-0.6b".into();
    model_error(OnnxEmbedder::new(&model, 1));
}

#[test]
fn zero_threads_are_invalid_input() {
    let dir = test_models().join("tiny-embedding");
    let result = OnnxEmbedder::with_format(&tiny_embedding_model(&dir, 768), 0, gemma_format());
    assert!(matches!(result, Err(Error::InvalidInput(_))), "{result:?}");
}

/// Missing or unusable files are `Error::Model` with id and file name (C08).
#[test]
fn missing_and_broken_files_are_model_errors_with_id_and_file() {
    let check = |prepare: &dyn Fn(&Path, &mut ResolvedModel), file: &str| {
        let temp = temp_dir();
        copy_model("tiny-embedding", temp.path());
        let mut model = tiny_embedding_model(temp.path(), 768);
        prepare(temp.path(), &mut model);
        let message = model_error(OnnxEmbedder::with_format(&model, 1, gemma_format()));
        assert!(
            message.contains("tiny-embedding") && message.contains(file),
            "{file}: {message}"
        );
    };
    check(
        &|dir, _| std::fs::remove_file(dir.join("model.onnx")).unwrap(),
        "model.onnx",
    );
    check(
        &|dir, _| std::fs::remove_file(dir.join("model.onnx_data")).unwrap(),
        "model.onnx_data",
    );
    check(
        &|dir, _| std::fs::remove_file(dir.join("tokenizer.json")).unwrap(),
        "tokenizer.json",
    );
    check(
        &|dir, model| {
            std::fs::copy(dir.join("model.onnx"), dir.join("second.onnx")).unwrap();
            model.entry.files.push(model.entry.files[0].clone());
            model.entry.files.last_mut().unwrap().path = "second.onnx".into();
        },
        "second.onnx",
    );
    check(
        &|_, model| model.entry.files.retain(|f| f.path != "model.onnx"),
        ".onnx",
    );
    check(
        &|_, model| model.entry.files.retain(|f| f.path != "tokenizer.json"),
        "tokenizer.json",
    );
    check(
        &|dir, _| {
            let noise: Vec<u8> = (0..4096_u32)
                .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
                .collect();
            std::fs::write(dir.join("model.onnx"), noise).unwrap();
        },
        "model.onnx",
    );
    check(
        &|dir, _| std::fs::write(dir.join("tokenizer.json"), "{ not json").unwrap(),
        "tokenizer.json",
    );
}

/// A graph without the inputs or outputs of the format is `Error::Model` (C08).
#[test]
fn a_graph_without_the_expected_inputs_or_outputs_is_a_model_error() {
    // The reranker graph as embedding model, the embedding graph as reranker.
    let temp = temp_dir();
    copy_model("tiny-reranker", temp.path());
    let model = ResolvedModel {
        entry: entry(
            "tiny-embedding",
            ModelRole::Embedding,
            &["model.onnx", "tokenizer.json"],
            Some(768),
        ),
        dir: temp.path().to_path_buf(),
    };
    let mut format = gemma_format();
    format.special_tokens = &["<s>"];
    let message = model_error(OnnxEmbedder::with_format(&model, 1, format));
    assert!(
        message.contains("tiny-embedding") && message.contains("input"),
        "{message}"
    );

    let temp = temp_dir();
    copy_model("tiny-embedding", temp.path());
    let model = ResolvedModel {
        entry: entry(
            "tiny-reranker",
            ModelRole::Reranker,
            &["model.onnx", "model.onnx_data", "tokenizer.json"],
            None,
        ),
        dir: temp.path().to_path_buf(),
    };
    let mut format = xlmr_format();
    format.special_tokens = &["<bos>"];
    let message = model_error(OnnxReranker::with_format(&model, 1, format));
    assert!(
        message.contains("tiny-reranker") && message.contains("input"),
        "{message}"
    );

    // Right inputs, wrong output name; wrong output shape.
    let dir = test_models().join("tiny-reranker");
    let mut format = xlmr_format();
    format.output = "scores";
    let message = model_error(OnnxReranker::with_format(
        &tiny_reranker_model(&dir),
        1,
        format,
    ));
    assert!(message.contains("output scores"), "{message}");
    let mut format = xlmr_format();
    format.output_shape = kb_models::format::RerankerOutput::Batch;
    let message = model_error(OnnxReranker::with_format(
        &tiny_reranker_model(&dir),
        1,
        format,
    ));
    assert!(message.contains("shape"), "{message}");
    // A tokenizer without the special tokens of the format.
    let mut format = xlmr_format();
    format.special_tokens = &["[CLS]"];
    let message = model_error(OnnxReranker::with_format(
        &tiny_reranker_model(&dir),
        1,
        format,
    ));
    assert!(message.contains("[CLS]"), "{message}");
}

fn snapshot(dir: &Path) -> BTreeMap<PathBuf, (u64, SystemTime)> {
    let mut files = BTreeMap::new();
    for item in std::fs::read_dir(dir).unwrap() {
        let item = item.unwrap();
        let meta = item.metadata().unwrap();
        files.insert(item.path(), (meta.len(), meta.modified().unwrap()));
    }
    files
}

fn set_read_only(dir: &Path, read_only: bool) {
    for item in std::fs::read_dir(dir).unwrap() {
        let path = item.unwrap().path();
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(read_only);
        std::fs::set_permissions(&path, permissions).unwrap();
    }
    let mut permissions = std::fs::metadata(dir).unwrap().permissions();
    permissions.set_readonly(read_only);
    std::fs::set_permissions(dir, permissions).unwrap();
}

/// A read-only model folder works, and no file is written at run time (C08).
#[tokio::test]
async fn a_read_only_folder_works_and_nothing_is_written() {
    let temp = temp_dir();
    let embedding = temp.path().join("embedding");
    let reranker = temp.path().join("reranker");
    std::fs::create_dir(&embedding).unwrap();
    std::fs::create_dir(&reranker).unwrap();
    copy_model("tiny-embedding", &embedding);
    copy_model("tiny-reranker", &reranker);
    set_read_only(&embedding, true);
    set_read_only(&reranker, true);
    let cwd = std::env::current_dir().unwrap();
    let before = (
        snapshot(temp.path()),
        snapshot(&embedding),
        snapshot(&reranker),
        snapshot(&cwd),
    );

    let result = async {
        let embedder = embedder_in(&embedding)?;
        let reranker =
            OnnxReranker::with_format(&tiny_reranker_model(&reranker), 2, xlmr_format())?;
        let chunks = sample_chunks(5);
        embedder.embed_query("Würde").await?;
        embedder
            .embed_documents(&chunks, CancellationToken::new())
            .await?;
        embedder
            .token_counter()
            .count_tokens("Würde des Menschen")
            .await?;
        reranker
            .rerank("Würde", &chunks, CancellationToken::new())
            .await?;
        Ok::<(), Error>(())
    }
    .await;
    let after = (
        snapshot(temp.path()),
        snapshot(&embedding),
        snapshot(&reranker),
        snapshot(&cwd),
    );
    set_read_only(&embedding, false);
    set_read_only(&reranker, false);
    result.unwrap();
    assert_eq!(before, after);
}

/// Tokenizer and session are loaded when built, not per call (C10): once built, the
/// files can be gone.
#[tokio::test]
async fn files_are_loaded_once_when_built() {
    let temp = temp_dir();
    let embedding = temp.path().join("embedding");
    let reranker_dir = temp.path().join("reranker");
    std::fs::create_dir(&embedding).unwrap();
    std::fs::create_dir(&reranker_dir).unwrap();
    copy_model("tiny-embedding", &embedding);
    copy_model("tiny-reranker", &reranker_dir);
    let embedder = embedder_in(&embedding).unwrap();
    let reranker =
        OnnxReranker::with_format(&tiny_reranker_model(&reranker_dir), 1, xlmr_format()).unwrap();
    let first = embedder.embed_query("Würde").await.unwrap();
    let first_scores = reranker
        .rerank("Würde", &sample_chunks(3), CancellationToken::new())
        .await
        .unwrap();

    std::fs::rename(&embedding, temp.path().join("gone-embedding")).unwrap();
    std::fs::rename(&reranker_dir, temp.path().join("gone-reranker")).unwrap();
    assert_eq!(embedder.embed_query("Würde").await.unwrap(), first);
    embedder
        .embed_documents(&sample_chunks(3), CancellationToken::new())
        .await
        .unwrap();
    embedder
        .token_counter()
        .count_tokens("Würde")
        .await
        .unwrap();
    let scores = reranker
        .rerank("Würde", &sample_chunks(3), CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(scores, first_scores);
}

/// Matryoshka: a dimension of 0 or above the graph output is `Error::Model` with both
/// numbers; 768, 512 and 256 give the first values, normalised again (C09).
#[tokio::test]
async fn matryoshka_cuts_and_normalises_again() {
    let dir = test_models().join("tiny-embedding");
    for (dimension, numbers) in [
        (0_u32, ["0", "768"]),
        (769, ["769", "768"]),
        (1024, ["1024", "768"]),
    ] {
        let message = model_error(OnnxEmbedder::with_format(
            &tiny_embedding_model(&dir, dimension),
            1,
            gemma_format(),
        ));
        assert!(numbers.iter().all(|n| message.contains(n)), "{message}");
    }
    let mut model = tiny_embedding_model(&dir, 768);
    model.entry.dimension = None;
    model_error(OnnxEmbedder::with_format(&model, 1, gemma_format()));

    let full = tiny_embedder_dim(768, 1);
    let chunks = sample_chunks(4);
    let query = "Wie lange dauert die Wahlperiode?";
    let full_query = full.embed_query(query).await.unwrap();
    let full_docs = full
        .embed_documents(&chunks, CancellationToken::new())
        .await
        .unwrap();
    for dimension in [768_u32, 512, 256] {
        let embedder = tiny_embedder_dim(dimension, 1);
        let query_vector = embedder.embed_query(query).await.unwrap();
        let docs = embedder
            .embed_documents(&chunks, CancellationToken::new())
            .await
            .unwrap();
        for (short, long) in
            std::iter::once((&query_vector, &full_query)).chain(docs.iter().zip(&full_docs))
        {
            assert_eq!(short.len(), dimension as usize);
            assert!((norm(short) - 1.0).abs() < 1e-5);
            let head = &long[..dimension as usize];
            let head_norm = norm(head);
            for (a, b) in short.iter().zip(head) {
                assert!((f64::from(*a) - f64::from(*b) / head_norm).abs() <= 1e-6);
            }
        }
    }
}
