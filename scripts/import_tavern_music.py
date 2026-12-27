"""Import the CC0 loop for offline builds. Requires ffmpeg with libvorbis."""
import hashlib
import json
from pathlib import Path
import subprocess
from urllib.request import urlopen


def main():
    root = Path(__file__).resolve().parents[1]
    meta = json.loads((root / "content/sources/tavern-music.json").read_bytes())
    folder = root / "assets/tavern"
    folder.mkdir(parents=True, exist_ok=True)
    for track in [dict(meta, id="inn", url=meta["loop"]), *meta["tracks"]]:
        convert(folder, track)


def convert(folder, meta):
    source = folder / (meta["id"] + Path(meta["url"]).suffix)
    if source.exists():
        data = source.read_bytes()
    else:
        with urlopen(meta["url"], timeout=60) as response:
            data = response.read()
    if hashlib.sha256(data).hexdigest() != meta["sha256"]:
        raise ValueError("Unexpected source audio SHA256")
    if not source.exists():
        source.write_bytes(data)
    output = folder / (meta["id"] + ".ogg")
    tmp = output.with_suffix(".tmp.ogg")
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", source,
                    "-c:a", "libvorbis", "-ar", "32000", "-q:a", "2", tmp], check=True)
    tmp.replace(output)
    print(output, hashlib.sha256(output.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
