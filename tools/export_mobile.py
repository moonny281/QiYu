#!/usr/bin/env python3
"""saved_model/ -> Android assets/tinyime/ (needs numpy only, no torch).
usage: python3 tools/export_mobile.py <saved_model_dir> <out_dir>"""
import sys, json, struct, zipfile, pickle, shutil, collections
import numpy as np

def load_pt(path):
    z = zipfile.ZipFile(path)
    pkl = next(n for n in z.namelist() if n.endswith('/data.pkl'))
    root = pkl[:-len('data.pkl')]
    dtypes = {'FloatStorage': np.float32, 'HalfStorage': np.float16}
    def rebuild(storage, offset, size, stride, *_):
        n = int(np.prod(size))
        return storage[offset:offset + n].reshape(size).astype(np.float32)
    class U(pickle.Unpickler):
        def find_class(self, mod, name):
            if name == '_rebuild_tensor_v2': return rebuild
            if mod == 'torch' and name in dtypes: return dtypes[name]
            if mod == 'collections' and name == 'OrderedDict': return collections.OrderedDict
            raise pickle.UnpicklingError(f'blocked: {mod}.{name}')
        def persistent_load(self, pid):
            _, dtype, key, _, _ = pid
            return np.frombuffer(z.read(f'{root}data/{key}'), dtype=dtype)
    return U(z.open(pkl)).load()

def matrix(f, w):
    s = np.maximum(np.abs(w).max(axis=1) / 127.0, 1e-12).astype('<f4')
    q = np.clip(np.rint(w / s[:, None]), -127, 127).astype(np.int8)
    f.write(struct.pack('<II', *w.shape)); f.write(s.tobytes()); f.write(q.tobytes())

def vector(f, v):
    f.write(struct.pack('<I', v.size)); f.write(v.astype('<f4').tobytes())

src, out = sys.argv[1], sys.argv[2]
ck = load_pt(f'{src}/ime_model.pt')
sd, cfg = ck['state_dict'], ck['config']
V, E, H, L = (cfg[k] for k in ('vocab_size', 'embed_dim', 'hidden_dim', 'num_layers'))
char2id = json.load(open(f'{src}/vocab.json', encoding='utf-8'))['char2id']
words = ['<UNK>'] * V
for w, i in char2id.items(): words[i] = w
with open(f'{out}/tinyime_int8.bin', 'wb') as f:
    f.write(b'TIME' + struct.pack('<IIIII', 1, V, E, H, L))
    matrix(f, sd['embed.weight'])
    for l in range(L):
        matrix(f, sd[f'gru.weight_ih_l{l}']); matrix(f, sd[f'gru.weight_hh_l{l}'])
        vector(f, sd[f'gru.bias_ih_l{l}']); vector(f, sd[f'gru.bias_hh_l{l}'])
    matrix(f, sd['proj.weight']); vector(f, sd['proj.bias'])
json.dump(words, open(f'{out}/vocab.json', 'w', encoding='utf-8'), ensure_ascii=False)
# not named .gz: the Android build would silently decompress and rename it
shutil.copy(f'{src}/cn_phrase_dict.tsv.gz', f'{out}/cn_phrase_dict.bin')
print('exported', V, E, H, L)
