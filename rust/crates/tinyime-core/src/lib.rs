mod model;
mod personalization;
mod pinyin;

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jfloat, jint, jstring, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use crate::model::{LoraAdapter, TinyImeModel};
use crate::personalization::{OnlineReranker, UserMemory};
use crate::pinyin::PinyinEngine;

struct ImeRuntime {
    model: Arc<TinyImeModel>,
    pinyin: PinyinEngine,
    memory: UserMemory,
    reranker: OnlineReranker,
    lora: LoraAdapter,
    replay_sentences: Vec<String>,
    user_dir: PathBuf,
}

static RUNTIME: OnceLock<Mutex<Option<ImeRuntime>>> = OnceLock::new();

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CandidateDto {
    text: String,
    #[serde(rename = "consumeSyls")]
    consume_syls: usize,
    /// raw input chars (apostrophes included) this candidate consumes
    #[serde(rename = "consumeChars", default)]
    consume_chars: usize,
    source: String,
    score: f32,
    features: [f32; 8],
}

fn get_jstring(env: &mut JNIEnv, s: JString) -> String {
    env.get_string(&s)
        .map(|js| js.into())
        .unwrap_or_default()
}

fn make_jstring(env: &mut JNIEnv, s: &str) -> jstring {
    env.new_string(s)
        .map(|js| js.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_tinyime_sdk_TinyImeNative_nativeInit(
    mut env: JNIEnv,
    _class: JClass,
    model_path: JString,
    vocab_path: JString,
    dict_path: JString,
    replay_path: JString,
    user_profile_dir: JString,
) -> jboolean {
    let m_path = get_jstring(&mut env, model_path);
    let v_path = get_jstring(&mut env, vocab_path);
    let d_path = get_jstring(&mut env, dict_path);
    let r_path = get_jstring(&mut env, replay_path);
    let u_dir = PathBuf::from(get_jstring(&mut env, user_profile_dir));

    let _ = std::fs::create_dir_all(&u_dir);

    let Ok(model) = TinyImeModel::load(Path::new(&m_path), Path::new(&v_path)) else {
        return JNI_FALSE;
    };

    let mut py = PinyinEngine::new();
    if !d_path.is_empty() && Path::new(&d_path).exists() {
        let _ = py.load_dict_gz(Path::new(&d_path));
    }

    let memory = UserMemory::load_or_default(&u_dir.join("user_memory.json"));
    let reranker = OnlineReranker::load_or_default(&u_dir.join("user_reranker.json"));
    let lora = LoraAdapter::load_or_new(
        &u_dir.join("user_lora.bin"),
        model.hidden_dim,
        model.embed_dim,
        model.vocab_size,
        8,
    );

    let replay_sentences: Vec<String> = std::fs::read_to_string(&r_path)
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();

    let cell = RUNTIME.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = cell.lock() {
        *guard = Some(ImeRuntime {
            model: Arc::new(model),
            pinyin: py,
            memory,
            reranker,
            lora,
            replay_sentences,
            user_dir: u_dir,
        });
        return JNI_TRUE;
    }
    JNI_FALSE
}

#[no_mangle]
pub extern "system" fn Java_com_tinyime_sdk_TinyImeNative_nativePredict(
    mut env: JNIEnv,
    _class: JClass,
    context: JString,
    pinyin_raw: JString,
    scene: jint,
) -> jstring {
    let ctx_str = get_jstring(&mut env, context);
    let py_str = get_jstring(&mut env, pinyin_raw);

    let Some(cell) = RUNTIME.get() else {
        return make_jstring(&mut env, "[]");
    };
    let Ok(guard) = cell.lock() else {
        return make_jstring(&mut env, "[]");
    };
    let Some(rt) = guard.as_ref() else {
        return make_jstring(&mut env, "[]");
    };

    let cands = predict(rt, &ctx_str, &py_str, scene);
    let json = serde_json::to_string(&cands).unwrap_or_else(|_| "[]".to_string());
    make_jstring(&mut env, &json)
}

fn consumed_chars(raw: &str, syls: &[String]) -> usize {
    let mut left: usize = syls.iter().map(|s| s.len()).sum();
    let mut n = 0;
    for c in raw.chars() {
        if left == 0 && c != '\'' {
            break;
        }
        if c.is_ascii_alphabetic() {
            left -= 1;
        }
        n += 1;
    }
    n
}

fn predict(rt: &ImeRuntime, ctx_str: &str, py_str: &str, scene: i32) -> Vec<CandidateDto> {
    let syls = rt.pinyin.segment_pinyin(&py_str);
    if syls.is_empty() {
        return Vec::new();
    }
    let syls = if syls.len() > 16 { &syls[..16] } else { &syls[..] };
    let py_key = syls.join(" ");

    let ctx_ids: Vec<usize> = if ctx_str.is_empty() {
        vec![rt.model.char_id('。')]
    } else {
        ctx_str.chars().map(|c| rt.model.char_id(c)).collect()
    };

    let ctx = rt.model.context(&ctx_ids, Some(&rt.lora));
    let mut raw_pool: Vec<(String, usize, String, f32, f32)> = Vec::new();
    let mut seen = HashSet::new();

    // 1. L1 用户个人记忆直接命中（毫秒级生效）
    for (w, u_sc) in rt.memory.lookup_user_words(&py_key).into_iter().take(6) {
        if seen.insert(w.clone()) {
            raw_pool.push((w, syls.len(), "个人记忆".to_string(), 1.0, u_sc));
        }
    }

    // 2. 82 万开源词库精确命中（全拼 / 简拼）
    for (w, wt) in rt.pinyin.lookup_exact(syls, 8) {
        if !rt.memory.banned_words.contains(&w) && seen.insert(w.clone()) {
            raw_pool.push((w, syls.len(), "词库".to_string(), ((wt as f32) + 1.0).ln() * 0.25, 0.0));
        }
    }

    // 3. 词库 DP 长句拼词
    if syls.len() >= 2 {
        for (w, _) in rt.pinyin.dp_segment_sentence(syls, 4) {
            if !rt.memory.banned_words.contains(&w) && seen.insert(w.clone()) {
                raw_pool.push((w, syls.len(), "整句拼词".to_string(), 1.5, 0.0));
            }
        }
    }

    // 4. 首词 / 首字候选（方便逐词微调）
    if syls.len() >= 3 {
        for (w, wt) in rt.pinyin.lookup_exact(&syls[..2], 2) {
            if !rt.memory.banned_words.contains(&w) && seen.insert(w.clone()) {
                raw_pool.push((w, 2, "首词".to_string(), ((wt as f32) + 1.0).ln() * 0.15, 0.0));
            }
        }
    }
    if syls.len() >= 2 {
        for (ch, wt) in rt.pinyin.lookup_exact(&syls[..1], 4) {
            if !rt.memory.banned_words.contains(&ch) && seen.insert(ch.clone()) {
                raw_pool.push((ch, 1, "首字".to_string(), ((wt as f32) + 1.0).ln() * 0.1, 0.0));
            }
        }
    }

    // 5. 提取 8 维特征 -> GRU + L3 LoRA 语义打分 -> L2 在线重排器排序
    let mut cands: Vec<CandidateDto> = Vec::with_capacity(raw_pool.len());
    for (word, consume, src, dict_sc, user_decayed) in raw_pool {
        let gru_sc = rt.model.score_after(&ctx, &word, Some(&rt.lora));
        let user_exact = if user_decayed > 0.0 { 1.0 } else { 0.0 };
        let bigram_sc = rt.memory.lookup_bigram_score(&ctx_str, &py_key, &word);
        let len_norm = (word.chars().count() as f32) / (syls.len().max(1) as f32);
        let scene_feat = (scene as f32) * 0.1;
        let skip_pen = (*rt.memory.skip_counts.get(&word).unwrap_or(&0) as f32).ln_1p();

        let feat = [
            gru_sc,
            dict_sc,
            user_exact,
            user_decayed,
            bigram_sc,
            len_norm,
            scene_feat,
            skip_pen,
        ];
        let final_score = rt.reranker.score(&feat);
        cands.push(CandidateDto {
            text: word,
            consume_syls: consume,
            consume_chars: consumed_chars(&py_str, &syls[..consume.min(syls.len())]),
            source: src,
            score: final_score,
            features: feat,
        });
    }

    cands.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    // 整句候选优先（最多 5 个），随后留给首词/首字，避免短词挤掉整句
    let (mut full, partial): (Vec<_>, Vec<_>) = cands.into_iter().partition(|c| c.consume_syls >= syls.len());
    let rest = full.split_off(full.len().min(5));
    let mut cands = full;
    cands.extend(partial.into_iter().take(5));
    cands.extend(rest);
    cands.truncate(12);

    cands
}

#[no_mangle]
pub extern "system" fn Java_com_tinyime_sdk_TinyImeNative_nativeCommit(
    mut env: JNIEnv,
    _class: JClass,
    context: JString,
    pinyin_raw: JString,
    chosen_index: jint,
    candidates_json: JString,
    is_sensitive_field: jboolean,
) {
    // 密码框/验证码框严格静默停录
    if is_sensitive_field == JNI_TRUE {
        return;
    }
    let ctx_str = get_jstring(&mut env, context);
    let py_str = get_jstring(&mut env, pinyin_raw);
    let cands_str = get_jstring(&mut env, candidates_json);
    let Ok(cands): Result<Vec<CandidateDto>, _> = serde_json::from_str(&cands_str) else {
        return;
    };
    let idx = chosen_index as usize;
    if idx >= cands.len() {
        return;
    }

    let Some(cell) = RUNTIME.get() else { return };
    let Ok(mut guard) = cell.lock() else { return };
    let Some(rt) = guard.as_mut() else { return };

    let syls = rt.pinyin.segment_pinyin(&py_str);
    let chosen = &cands[idx];
    let used_n = chosen.consume_syls.min(syls.len());
    let py_key = if used_n > 0 { syls[..used_n].join(" ") } else { syls.join(" ") };

    // 只把消费长度相同的靠前候选视为“被跳过”，选首字不惩罚整句
    let skipped: Vec<&CandidateDto> = cands[..idx].iter().filter(|c| c.consume_syls == chosen.consume_syls).collect();
    let skipped_words: Vec<String> = skipped.iter().map(|c| c.text.clone()).collect();
    let skipped_feats: Vec<[f32; 8]> = skipped.iter().map(|c| c.features).collect();

    // 更新 L1 实时记忆
    rt.memory.record_commit(&ctx_str, &py_key, &chosen.text, &skipped_words);
    // 更新 L2 在线重排器（仅在用户跳过前面候选时触发纠偏）
    if !skipped_feats.is_empty() {
        rt.reranker.update_pairwise(&chosen.features, &skipped_feats, 0.05);
    }

    let _ = rt.memory.save(&rt.user_dir.join("user_memory.json"));
    let _ = rt.reranker.save(&rt.user_dir.join("user_reranker.json"));
}

#[no_mangle]
pub extern "system" fn Java_com_tinyime_sdk_TinyImeNative_nativeLearnPhrase(
    mut env: JNIEnv,
    _class: JClass,
    pinyin_raw: JString,
    word: JString,
) {
    let py = get_jstring(&mut env, pinyin_raw);
    let w = get_jstring(&mut env, word);
    let Some(cell) = RUNTIME.get() else { return };
    let Ok(mut guard) = cell.lock() else { return };
    let Some(rt) = guard.as_mut() else { return };
    let key = rt.pinyin.segment_pinyin(&py).join(" ");
    rt.memory.record_commit("", &key, &w, &[]);
    let _ = rt.memory.save(&rt.user_dir.join("user_memory.json"));
}

#[no_mangle]
pub extern "system" fn Java_com_tinyime_sdk_TinyImeNative_nativeDemoteWord(
    mut env: JNIEnv,
    _class: JClass,
    word: JString,
) {
    let w = get_jstring(&mut env, word);
    let Some(cell) = RUNTIME.get() else { return };
    let Ok(mut guard) = cell.lock() else { return };
    let Some(rt) = guard.as_mut() else { return };
    rt.memory.demote_or_ban(&w);
    let _ = rt.memory.save(&rt.user_dir.join("user_memory.json"));
}

#[no_mangle]
pub extern "system" fn Java_com_tinyime_sdk_TinyImeNative_nativeRunIdleLoraFinetune(
    mut env: JNIEnv,
    _class: JClass,
    epochs: jint,
    lr: jfloat,
) -> jstring {
    let Some(cell) = RUNTIME.get() else {
        return make_jstring(&mut env, r#"{"ok":false}"#);
    };
    let Ok(mut guard) = cell.lock() else {
        return make_jstring(&mut env, r#"{"ok":false}"#);
    };
    let Some(rt) = guard.as_mut() else {
        return make_jstring(&mut env, r#"{"ok":false}"#);
    };
    let model = rt.model.clone();
    let mut lora = rt.lora.clone();
    let history: Vec<String> = rt.memory.clean_history.iter().rev().take(120).cloned().collect();
    let replay = rt.replay_sentences.clone();
    let path = rt.user_dir.join("user_lora.bin");
    drop(guard);

    let (tokens, avg_loss) = lora.finetune_on_device(
        &model,
        &history,
        &replay,
        lr.clamp(1e-5, 5e-3),
        (epochs as usize).clamp(1, 5),
    );
    let Ok(mut guard) = cell.lock() else {
        return make_jstring(&mut env, r#"{"ok":false}"#);
    };
    let Some(rt) = guard.as_mut() else {
        return make_jstring(&mut env, r#"{"ok":false}"#);
    };
    // the user cleared their data while we were training: discard the result
    if rt.memory.clean_history.is_empty() {
        return make_jstring(&mut env, r#"{"ok":false}"#);
    }
    let _ = lora.save(&path);
    rt.lora = lora;
    let out = format!(
        r#"{{"ok":true,"tokens":{},"avgLoss":{:.4},"totalSteps":{}}}"#,
        tokens, avg_loss, rt.lora.steps_trained
    );
    make_jstring(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_com_tinyime_sdk_TinyImeNative_nativeResetUserProfile(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    let Some(cell) = RUNTIME.get() else { return JNI_FALSE };
    let Ok(mut guard) = cell.lock() else { return JNI_FALSE };
    let Some(rt) = guard.as_mut() else { return JNI_FALSE };

    rt.memory = UserMemory::default();
    rt.reranker = OnlineReranker::default();
    rt.lora = LoraAdapter::new(rt.model.hidden_dim, rt.model.embed_dim, rt.model.vocab_size, 8);

    let _ = std::fs::remove_file(rt.user_dir.join("user_memory.json"));
    let _ = std::fs::remove_file(rt.user_dir.join("user_reranker.json"));
    let _ = std::fs::remove_file(rt.user_dir.join("user_lora.bin"));
    JNI_TRUE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_assets() {
        let a = Path::new("../../../android/app/src/main/assets/tinyime");
        if !a.join("tinyime_int8.bin").exists() {
            return;
        }
        let model = TinyImeModel::load(&a.join("tinyime_int8.bin"), &a.join("vocab.json")).unwrap();
        let mut pinyin = PinyinEngine::new();
        pinyin.load_dict_gz(&a.join("cn_phrase_dict.bin")).unwrap();
        let lora = LoraAdapter::new(model.hidden_dim, model.embed_dim, model.vocab_size, 8);
        let rt = ImeRuntime {
            model: Arc::new(model),
            pinyin,
            memory: UserMemory::default(),
            reranker: OnlineReranker::default(),
            lora,
            replay_sentences: Vec::new(),
            user_dir: PathBuf::new(),
        };
        for q in ["rengongzhineng", "woxiangquxishuangbannalvyou", "nihao", "xi'an", "zg"] {
            let t = std::time::Instant::now();
            let c = predict(&rt, "", q, 0);
            let top: Vec<_> = c.iter().take(5).map(|c| (&c.text, c.consume_chars)).collect();
            println!("{q}: {top:?} {:?}", t.elapsed());
            assert!(!c.is_empty());
            if q == "rengongzhineng" { assert_eq!(c[0].text, "人工智能"); }
            if q.starts_with("woxiang") { assert_eq!(c[0].text, "我想去西双版纳旅游"); }
        }
    }
}
