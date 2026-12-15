"""Prepare a pinned, local test corpus. Run with uv run --with duckdb==1.5.6 tests/magpie.py."""
import hashlib
from pathlib import Path
import subprocess

import duckdb

REVISION = "1c371498e39ea5968317559d564e98dd22541195"
BASE = f"https://huggingface.co/datasets/Magpie-Align/Magpie-Air-300K-Filtered/resolve/{REVISION}/data"
FILES = {
    "train-00000-of-00002.parquet": "69fa14f114308151e5198d2949f385360784ec556dd6ac3bef96f0be017281e9",
    "train-00001-of-00002.parquet": "c455f551a6eb53f2214338d974851660de56eb1d5e47abf52aa5f5bbf9ac8e41",
}
# Reviewed, zero-based rows from the first shard. Keep live requests bounded.
LIVE = [1, 14, 90, 172, 260, 359, 554, 1132, 2502, 2682, 3317, 5400, 7418, 16876, 28528, 39719]
ROOT = Path("target/magpie")


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def prepare():
    ROOT.mkdir(parents=True, exist_ok=True)
    db = duckdb.connect()
    db.execute("SET threads=1")
    for index, (name, checksum) in enumerate(FILES.items()):
        path = ROOT / name
        if not path.exists():
            temp = path.with_suffix(".part")
            subprocess.run(["curl", "--proto", "=https", "--max-filesize", "250000000",
                            "-fsSL", f"{BASE}/{name}", "-o", str(temp)], check=True)
            if digest(temp) != checksum:
                raise ValueError(f"Checksum mismatch in {name}")
            temp.replace(path)
        elif digest(path) != checksum:
            raise ValueError(f"Checksum mismatch in {name}")
        db.execute(f"""
            CREATE OR REPLACE VIEW prompts AS
            SELECT file_row_number AS id, conversations[1].value AS prompt,
                   conversations[1].from AS role
            FROM read_parquet('{path}', file_row_number=true)
        """)
        count, valid = db.execute("""
            SELECT count(*),count(*) FILTER (WHERE role='human' AND length(trim(prompt))>0)
            FROM prompts
        """).fetchone()
        if count != 150000 or valid != count:
            raise ValueError(f"Unexpected prompt count for {name}: {count}, valid: {valid}")
        if index == 0:
            live = ",".join(map(str, LIVE))
            db.execute(f"""COPY (SELECT id, prompt FROM prompts WHERE id IN ({live}) ORDER BY id)
                       TO '{ROOT}/live.jsonl' (FORMAT JSON)""")
            print("Live sample SHA-256", digest(ROOT / "live.jsonl"), flush=True)
        db.execute(f"""COPY (SELECT id, prompt FROM prompts ORDER BY id)
                   TO '{ROOT}/{index}.jsonl' (FORMAT JSON)""")
        print(name, count, "human prompts", flush=True)


if __name__ == "__main__":
    prepare()
