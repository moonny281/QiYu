use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;

pub struct Int8Matrix {
    pub rows: usize,
    pub cols: usize,
    pub scales: Vec<f32>,
    pub data: Vec<i8>,
}

impl Int8Matrix {
    fn read_from<R: Read>(r: &mut R) -> std::io::Result<Self> {
        let rows = read_u32(r)? as usize;
        let cols = read_u32(r)? as usize;
        let scales = read_f32_vec(r, rows)?;
        let mut raw = vec![0u8; rows * cols];
        r.read_exact(&mut raw)?;
        let data: Vec<i8> = raw.into_iter().map(|b| b as i8).collect();
        Ok(Self { rows, cols, scales, data })
    }

    /// 取出第 row 行并反量化为 f32 向量
    pub fn row_f32(&self, row: usize, out: &mut [f32]) {
        let scale = self.scales[row];
        let base = row * self.cols;
        let slice = &self.data[base..base + self.cols];
        for i in 0..self.cols {
            out[i] = (slice[i] as f32) * scale;
        }
    }

    /// 矩阵向量乘：out[r] = dot(W[r], x)
    pub fn matvec(&self, x: &[f32], out: &mut [f32]) {
        for r in 0..self.rows {
            let scale = self.scales[r];
            let base = r * self.cols;
            let row = &self.data[base..base + self.cols];
            let mut acc = 0.0f32;
            for c in 0..self.cols {
                acc += (row[c] as f32) * x[c];
            }
            out[r] = acc * scale;
        }
    }

    /// 单行点积（用于 Weight Tying 稀疏候选打分，仅算候选字，微秒级）
    pub fn dot_row(&self, row: usize, x: &[f32]) -> f32 {
        let scale = self.scales[row];
        let base = row * self.cols;
        let slice = &self.data[base..base + self.cols];
        let mut acc = 0.0f32;
        for c in 0..self.cols {
            acc += (slice[c] as f32) * x[c];
        }
        acc * scale
    }
}

pub struct GruLayer {
    pub w_ih: Int8Matrix, // [3*H, in_dim]
    pub w_hh: Int8Matrix, // [3*H, H]
    pub b_ih: Vec<f32>,   // [3*H]
    pub b_hh: Vec<f32>,   // [3*H]
}

pub struct TinyImeModel {
    pub vocab_size: usize,
    pub embed_dim: usize,
    pub hidden_dim: usize,
    pub num_layers: usize,
    pub embed: Int8Matrix,
    pub layers: Vec<GruLayer>,
    pub proj_w: Int8Matrix, // [E, H]
    pub proj_b: Vec<f32>,   // [E]
    pub char2id: HashMap<char, usize>,
    pub id2char: Vec<String>,
}

#[derive(Clone)]
pub struct GruState {
    pub h: Vec<Vec<f32>>, // [num_layers][hidden_dim]
}

impl GruState {
    pub fn zeros(num_layers: usize, hidden_dim: usize) -> Self {
        Self {
            h: vec![vec![0.0f32; hidden_dim]; num_layers],
        }
    }
}

#[derive(Clone)]
/// L3 端侧 LoRA 句式适配侧载（仅挂载在 proj 层 + 常用字偏置，约 70KB，零外部训练框架依赖）
pub struct LoraAdapter {
    pub hidden_dim: usize,
    pub embed_dim: usize,
    pub vocab_size: usize,
    pub rank: usize,
    pub alpha: f32,
    pub lora_a: Vec<f32>,    // [rank, hidden_dim]
    pub lora_b: Vec<f32>,    // [embed_dim, rank]
    pub user_bias: Vec<f32>, // [vocab_size]
    pub steps_trained: u64,
}

impl LoraAdapter {
    pub fn new(hidden_dim: usize, embed_dim: usize, vocab_size: usize, rank: usize) -> Self {
        // A 用确定性微小正弦初值，B 初始化为 0，确保冷启动与基础模型 100% 一致
        let mut lora_a = vec![0.0f32; rank * hidden_dim];
        for i in 0..lora_a.len() {
            lora_a[i] = ((i as f32 * 0.137).sin()) * 0.02;
        }
        Self {
            hidden_dim,
            embed_dim,
            vocab_size,
            rank,
            alpha: rank as f32,
            lora_a,
            lora_b: vec![0.0f32; embed_dim * rank],
            user_bias: vec![0.0f32; vocab_size],
            steps_trained: 0,
        }
    }

    pub fn load_or_new(path: &Path, hidden_dim: usize, embed_dim: usize, vocab_size: usize, rank: usize) -> Self {
        if let Ok(file) = File::open(path) {
            let mut r = BufReader::new(file);
            if let Ok(loaded) = Self::read_from(&mut r) {
                if loaded.hidden_dim == hidden_dim
                    && loaded.embed_dim == embed_dim
                    && loaded.vocab_size == vocab_size
                {
                    return loaded;
                }
            }
        }
        Self::new(hidden_dim, embed_dim, vocab_size, rank)
    }

    fn read_from<R: Read>(r: &mut R) -> std::io::Result<Self> {
        let mut magic = [0u8; 4];
        r.read_exact(&mut magic)?;
        if &magic != b"LORA" {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "bad lora magic"));
        }
        let hidden_dim = read_u32(r)? as usize;
        let embed_dim = read_u32(r)? as usize;
        let vocab_size = read_u32(r)? as usize;
        let rank = read_u32(r)? as usize;
        let alpha = read_f32(r)?;
        let steps_trained = read_u32(r)? as u64;
        let lora_a = read_f32_vec(r, rank * hidden_dim)?;
        let lora_b = read_f32_vec(r, embed_dim * rank)?;
        let user_bias = read_f32_vec(r, vocab_size)?;
        Ok(Self {
            hidden_dim,
            embed_dim,
            vocab_size,
            rank,
            alpha,
            lora_a,
            lora_b,
            user_bias,
            steps_trained,
        })
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let file = File::create(path)?;
        let mut w = BufWriter::new(file);
        w.write_all(b"LORA")?;
        w.write_all(&(self.hidden_dim as u32).to_le_bytes())?;
        w.write_all(&(self.embed_dim as u32).to_le_bytes())?;
        w.write_all(&(self.vocab_size as u32).to_le_bytes())?;
        w.write_all(&(self.rank as u32).to_le_bytes())?;
        w.write_all(&self.alpha.to_le_bytes())?;
        w.write_all(&(self.steps_trained as u32).to_le_bytes())?;
        write_f32_vec(&mut w, &self.lora_a)?;
        write_f32_vec(&mut w, &self.lora_b)?;
        write_f32_vec(&mut w, &self.user_bias)?;
        w.flush()
    }

    /// 计算 LoRA 旁路增量：delta = (alpha / rank) * B @ (A @ h)
    pub fn apply_delta(&self, h: &[f32], out_proj: &mut [f32]) {
        let scale = self.alpha / (self.rank as f32);
        let mut mid = vec![0.0f32; self.rank];
        for r in 0..self.rank {
            let base = r * self.hidden_dim;
            let mut acc = 0.0f32;
            for j in 0..self.hidden_dim {
                acc += self.lora_a[base + j] * h[j];
            }
            mid[r] = acc;
        }
        for e in 0..self.embed_dim {
            let base = e * self.rank;
            let mut acc = 0.0f32;
            for r in 0..self.rank {
                acc += self.lora_b[base + r] * mid[r];
            }
            out_proj[e] += acc * scale;
        }
    }

    /// 纯 Rust 零依赖端侧 LoRA 空闲微调（混入通用回放句防遗忘，只更新 proj LoRA + user_bias）
    pub fn finetune_on_device(
        &mut self,
        model: &TinyImeModel,
        user_sentences: &[String],
        replay_sentences: &[String],
        lr: f32,
        epochs: usize,
    ) -> (usize, f32) {
        if user_sentences.is_empty() {
            return (0, 0.0);
        }
        // 80% 用户干净上屏句 + 20% 通用回放句（防止灾难性遗忘）
        let mut batch: Vec<&String> = user_sentences.iter().collect();
        let replay_n = (user_sentences.len() / 4).max(4).min(replay_sentences.len());
        for s in replay_sentences.iter().take(replay_n) {
            batch.push(s);
        }

        let scale = self.alpha / (self.rank as f32);
        let mut total_loss = 0.0f32;
        let mut total_tokens = 0usize;
        let mut logits = vec![0.0f32; model.vocab_size];
        let mut probs = vec![0.0f32; model.vocab_size];
        let mut d_proj = vec![0.0f32; model.embed_dim];
        let mut mid = vec![0.0f32; self.rank];
        let mut d_mid = vec![0.0f32; self.rank];
        let mut emb_row = vec![0.0f32; model.embed_dim];

        for _ in 0..epochs {
            for sent in &batch {
                let ids: Vec<usize> = sent
                    .chars()
                    .map(|c| *model.char2id.get(&c).unwrap_or(&1))
                    .collect();
                if ids.len() < 2 {
                    continue;
                }
                let mut state = GruState::zeros(model.num_layers, model.hidden_dim);
                for t in 0..(ids.len() - 1) {
                    let x_id = ids[t];
                    let y_id = ids[t + 1];
                    if y_id <= 1 {
                        let _ = model.gru_step_only(x_id, &mut state);
                        continue;
                    }
                    // 1. 冻结 GRU 前向得到隐状态 h_last
                    let h_last = model.gru_step_only(x_id, &mut state);

                    // 2. proj + LoRA
                    let mut proj = vec![0.0f32; model.embed_dim];
                    model.proj_w.matvec(&h_last, &mut proj);
                    for i in 0..model.embed_dim {
                        proj[i] += model.proj_b[i];
                    }
                    for r in 0..self.rank {
                        let base = r * self.hidden_dim;
                        let mut acc = 0.0f32;
                        for j in 0..self.hidden_dim {
                            acc += self.lora_a[base + j] * h_last[j];
                        }
                        mid[r] = acc;
                    }
                    for e in 0..model.embed_dim {
                        let base = e * self.rank;
                        let mut acc = 0.0f32;
                        for r in 0..self.rank {
                            acc += self.lora_b[base + r] * mid[r];
                        }
                        proj[e] += acc * scale;
                    }

                    // 3. 全词表 logits + softmax
                    let mut max_l = f32::NEG_INFINITY;
                    for v in 0..model.vocab_size {
                        let lv = model.embed.dot_row(v, &proj) + self.user_bias[v];
                        logits[v] = lv;
                        if lv > max_l {
                            max_l = lv;
                        }
                    }
                    let mut sum_exp = 0.0f32;
                    for v in 0..model.vocab_size {
                        let ex = (logits[v] - max_l).exp();
                        probs[v] = ex;
                        sum_exp += ex;
                    }
                    let inv = 1.0 / sum_exp.max(1e-12);
                    for v in 0..model.vocab_size {
                        probs[v] *= inv;
                    }

                    let p_y = probs[y_id].max(1e-9);
                    total_loss += -p_y.ln();
                    total_tokens += 1;

                    // 4. 仅更新 user_bias 和 proj LoRA (A, B)，带幅度限幅防遗忘
                    d_proj.fill(0.0);
                    for v in 0..model.vocab_size {
                        let g = probs[v] - if v == y_id { 1.0 } else { 0.0 };
                        // 稀疏加速：忽略极小梯度
                        if g.abs() > 1e-4 {
                            self.user_bias[v] = (self.user_bias[v] - lr * 0.5 * g).clamp(-1.5, 1.5);
                            model.embed.row_f32(v, &mut emb_row);
                            for e in 0..model.embed_dim {
                                d_proj[e] += g * emb_row[e];
                            }
                        }
                    }

                    // 梯度裁剪 + 更新 B, A
                    d_mid.fill(0.0);
                    for e in 0..model.embed_dim {
                        let ge = (d_proj[e] * scale).clamp(-1.0, 1.0);
                        let base = e * self.rank;
                        for r in 0..self.rank {
                            d_mid[r] += self.lora_b[base + r] * ge;
                            self.lora_b[base + r] =
                                (self.lora_b[base + r] - lr * (ge * mid[r] + 0.001 * self.lora_b[base + r]))
                                    .clamp(-0.5, 0.5);
                        }
                    }
                    for r in 0..self.rank {
                        let gr = d_mid[r].clamp(-1.0, 1.0);
                        let base = r * self.hidden_dim;
                        for j in 0..self.hidden_dim {
                            self.lora_a[base + j] =
                                (self.lora_a[base + j] - lr * (gr * h_last[j] + 0.001 * self.lora_a[base + j]))
                                    .clamp(-0.5, 0.5);
                        }
                    }
                    self.steps_trained += 1;
                }
            }
        }
        let avg_loss = if total_tokens > 0 { total_loss / (total_tokens as f32) } else { 0.0 };
        (total_tokens, avg_loss)
    }
}

impl TinyImeModel {
    pub fn load(bin_path: &Path, vocab_path: &Path) -> std::io::Result<Self> {
        let vocab_text = std::fs::read_to_string(vocab_path)?;
        let id2char: Vec<String> = serde_json::from_str(&vocab_text)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let mut char2id = HashMap::with_capacity(id2char.len());
        for (idx, s) in id2char.iter().enumerate() {
            let mut chars = s.chars();
            if let (Some(ch), None) = (chars.next(), chars.next()) {
                char2id.insert(ch, idx);
            }
        }

        let file = File::open(bin_path)?;
        let mut r = BufReader::new(file);
        let mut magic = [0u8; 4];
        r.read_exact(&mut magic)?;
        if &magic != b"TIME" {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "Invalid TinyIME magic"));
        }
        let _version = read_u32(&mut r)?;
        let vocab_size = read_u32(&mut r)? as usize;
        let embed_dim = read_u32(&mut r)? as usize;
        let hidden_dim = read_u32(&mut r)? as usize;
        let num_layers = read_u32(&mut r)? as usize;

        let embed = Int8Matrix::read_from(&mut r)?;
        let mut layers = Vec::with_capacity(num_layers);
        for _ in 0..num_layers {
            let w_ih = Int8Matrix::read_from(&mut r)?;
            let w_hh = Int8Matrix::read_from(&mut r)?;
            let b_ih = read_vec_with_len(&mut r)?;
            let b_hh = read_vec_with_len(&mut r)?;
            layers.push(GruLayer { w_ih, w_hh, b_ih, b_hh });
        }
        let proj_w = Int8Matrix::read_from(&mut r)?;
        let proj_b = read_vec_with_len(&mut r)?;

        Ok(Self {
            vocab_size,
            embed_dim,
            hidden_dim,
            num_layers,
            embed,
            layers,
            proj_w,
            proj_b,
            char2id,
            id2char,
        })
    }

    pub fn char_id(&self, c: char) -> usize {
        *self.char2id.get(&c).unwrap_or(&1)
    }

    /// 单步 GRU 前向（精确对齐 PyTorch nn.GRU 的 r, z, n 门顺序）
    pub fn gru_step_only(&self, token_id: usize, state: &mut GruState) -> Vec<f32> {
        let mut x = vec![0.0f32; self.embed_dim];
        let safe_id = if token_id < self.vocab_size { token_id } else { 1 };
        self.embed.row_f32(safe_id, &mut x);

        let h_dim = self.hidden_dim;
        let mut cur_in = x;
        let mut gi = vec![0.0f32; 3 * h_dim];
        let mut gh = vec![0.0f32; 3 * h_dim];

        for l in 0..self.num_layers {
            let layer = &self.layers[l];
            layer.w_ih.matvec(&cur_in, &mut gi);
            layer.w_hh.matvec(&state.h[l], &mut gh);
            let mut next_h = vec![0.0f32; h_dim];
            for i in 0..h_dim {
                let r = sigmoid(gi[i] + layer.b_ih[i] + gh[i] + layer.b_hh[i]);
                let z = sigmoid(gi[h_dim + i] + layer.b_ih[h_dim + i] + gh[h_dim + i] + layer.b_hh[h_dim + i]);
                let n = (gi[2 * h_dim + i]
                    + layer.b_ih[2 * h_dim + i]
                    + r * (gh[2 * h_dim + i] + layer.b_hh[2 * h_dim + i]))
                    .tanh();
                next_h[i] = (1.0 - z) * n + z * state.h[l][i];
            }
            state.h[l] = next_h.clone();
            cur_in = next_h;
        }
        cur_in
    }

    /// 单步前向并返回投影后的 embed_dim 向量（含可选 L3 LoRA 旁路融合）
    pub fn step_proj(&self, token_id: usize, state: &mut GruState, lora: Option<&LoraAdapter>) -> Vec<f32> {
        let h_last = self.gru_step_only(token_id, state);
        let mut proj = vec![0.0f32; self.embed_dim];
        self.proj_w.matvec(&h_last, &mut proj);
        for i in 0..self.embed_dim {
            proj[i] += self.proj_b[i];
        }
        if let Some(adapter) = lora {
            adapter.apply_delta(&h_last, &mut proj);
        }
        proj
    }

    /// 上文只前向一次，所有候选共享该状态
    pub fn context(&self, ctx_ids: &[usize], lora: Option<&LoraAdapter>) -> (GruState, Vec<f32>) {
        let mut state = GruState::zeros(self.num_layers, self.hidden_dim);
        let start = ctx_ids.len().saturating_sub(24);
        let mut proj = vec![0.0f32; self.embed_dim];
        for &cid in &ctx_ids[start..] {
            proj = self.step_proj(cid, &mut state, lora);
        }
        (state, proj)
    }

    /// 计算候选词在给定上文之后的平均对数得分
    pub fn score_after(&self, ctx: &(GruState, Vec<f32>), text: &str, lora: Option<&LoraAdapter>) -> f32 {
        let (mut state, mut proj) = ctx.clone();
        let mut total = 0.0f32;
        let mut count = 0usize;
        for ch in text.chars() {
            let cid = self.char_id(ch);
            if cid == 1 {
                total -= 6.5;
            } else {
                total += self.embed.dot_row(cid, &proj) + lora.map_or(0.0, |a| a.user_bias[cid]);
            }
            proj = self.step_proj(cid, &mut state, lora);
            count += 1;
        }
        if count == 0 { 0.0 } else { total / (count as f32) }
    }
}

#[inline]
fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

fn read_u32<R: Read>(r: &mut R) -> std::io::Result<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}

fn read_f32<R: Read>(r: &mut R) -> std::io::Result<f32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(f32::from_le_bytes(b))
}

fn read_f32_vec<R: Read>(r: &mut R, len: usize) -> std::io::Result<Vec<f32>> {
    let mut raw = vec![0u8; len * 4];
    r.read_exact(&mut raw)?;
    let mut out = Vec::with_capacity(len);
    for chunk in raw.chunks_exact(4) {
        out.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    Ok(out)
}

fn read_vec_with_len<R: Read>(r: &mut R) -> std::io::Result<Vec<f32>> {
    let len = read_u32(r)? as usize;
    read_f32_vec(r, len)
}

fn write_f32_vec<W: Write>(w: &mut W, v: &[f32]) -> std::io::Result<()> {
    for &x in v {
        w.write_all(&x.to_le_bytes())?;
    }
    Ok(())
}
