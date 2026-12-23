# Minimal stand-in for `zip -u ARCHIVE FILE...`: adds or replaces entries.
import sys, zipfile, os, shutil, tempfile
args = [a for a in sys.argv[1:] if a != "-u"]
archive, files = args[0], args[1:]
names = {f.replace("\\", "/") for f in files}
tmp = archive + ".tmp"
with zipfile.ZipFile(archive) as src, zipfile.ZipFile(tmp, "w") as dst:
    for item in src.infolist():
        if item.filename not in names:
            dst.writestr(item, src.read(item.filename))
    for f in files:
        dst.write(f, f.replace("\\", "/"), compress_type=zipfile.ZIP_DEFLATED)
os.replace(tmp, archive)
print("zip-shim: added", ", ".join(sorted(names)))
