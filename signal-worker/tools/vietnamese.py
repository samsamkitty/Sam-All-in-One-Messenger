"""Build the optional local Vietnamese statistics pack. Requires duckdb.
Usage: python vietnamese.py INPUT_DIR OUTPUT_JSON
Input names, pinned source revisions and licenses are listed below.
No account data or example conversations are used in the output.
"""
import csv, json, re, statistics, sys
from collections import defaultdict, Counter
from pathlib import Path
import duckdb

base, dest = map(Path, sys.argv[1:])
sources = {
    'lex.csv': ['https://github.com/ngxtnhi/ViLexNorm/blob/1070c6b9b00830fad278f48d9797df9ae1c942ac/data/train.csv','CC BY-NC-SA 4.0'],
    'train.csv': ['https://huggingface.co/datasets/ura-hcmut/UIT-VSMEC/blob/ab642b189eff31fdb781cca7c4c34dee3ee0f1de/train.csv','CC BY-NC-SA 4.0'],
    'daily.parquet': ['https://huggingface.co/datasets/vietgpt/daily_dialog_vi/blob/7f0c6eef81786872a00938f1fb942aee930a1508/data/train-00000-of-00001-5a411ff1d08a9972.parquet','unspecified, local statistics only'],
    'chat.jsonl': ['https://huggingface.co/datasets/MrCookieDev/Vietnamese-Chatting-Dataset/blob/9491ec151089c13a80a1bf901090c2365b1e4bda/hypermamba_data.jsonl','Apache-2.0']
}
def words(text):
    return re.findall(r"[^\W\d_]+",text.lower())
def rows(name):
    with (base/name).open(encoding="utf-8-sig") as f:
        yield from csv.DictReader(f)

counts = defaultdict(Counter)
for r in rows("lex.csv"):
    a,b=map(words,(r["original"],r["normalized"]))
    if len(a)==len(b):
        for i,j in zip(a,b):
            if i!=j: counts[i][j]+=1
allowed=set("ko đc r z dc iu khum lun j v hong trc cx gòi lm thui hông nhìu zô zị ik zui nt chx mn wa nx k bít thik hok hem roài rùi ròi hqa hum thoy".split())
lex={}
for i,c in counts.items():
    j,n=c.most_common(1)[0]
    if i in allowed and n>=8 and n>=0.8*sum(c.values()): lex[i]=j
moods=defaultdict(Counter)
for r in rows("train.csv"):
    w=[lex.get(t,t) for t in words(r["Sentence"])]
    for p in set(w+[' '.join(x) for x in zip(w,w[1:])]):
        moods[p][r["Emotion"]]+=1
reviewed = set("nước mắt|huhu|sợ quá|khổ thân|haha|cảm ơn|hahaha|dễ thương|tiếc|hạnh phúc|luôn hả|sợ lắm|sợ vãi|hú hồn|luôn à|kkk|sợ nhất|kaka|bất ngờ|chuyện buồn|tổn thương|khốn nạn|hihi|chúc mừng|đau lòng|buồn quá|đáng yêu|cười ỉa|ám ảnh|cười vãi|buồn cười".split('|'))
emotion={}
for p,c in moods.items():
    label,n=c.most_common(1)[0]
    if p in reviewed and n>=6 and n>=.73*sum(c.values()) and label not in ('Other','Disgust'):
        emotion[p]=label

# Learn response size only from short social exchanges in both corpora.
def lengths(pairs):
    buckets=defaultdict(list)
    for a,b in pairs:
        w=words(a)
        if not w or len(w)>22 or not 1<=len(words(b))<=20: continue
        kind='ask' if '?' in a else 'short' if len(w)<=5 else 'tell'
        buckets[kind].append(len(words(b)))
    return {k:[len(v),int(statistics.median(v))] for k,v in buckets.items() if len(v)>=10}

db=duckdb.connect()
dialogs=db.execute('select dialog from read_parquet(?)',[str(base/'daily.parquet')]).fetchall()
daily=lengths((a[2:],b[2:]) for (d,) in dialogs for a,b in zip(d,d[1:]))
with (base/'chat.jsonl').open() as f:
    conversations=[json.loads(line)['messages'] for line in f if line.strip()]
chat=lengths((a['content'],b['content']) for d in conversations for a,b in zip(d,d[1:])
             if a['role']=='user' and b['role']=='assistant')
if not (lex and emotion and daily and chat): raise ValueError("Missing statistics")
pack=dict(version=1,sources=sources,lex=lex,emotion=emotion,daily=daily,chat=chat)
dest.write_text(json.dumps(pack,ensure_ascii=False,sort_keys=True,indent=2))
print(lex,emotion,daily,chat)
