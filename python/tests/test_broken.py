"""Files broken on purpose: only ``CspFormatError`` may come out of the readers.

Each case is numbered and repeatable. ``CSP_FORMAT_CASES`` sets how many run
for each file (CI runs more than the default)."""
from __future__ import annotations

import contextlib
import os
import random
import sqlite3
import struct
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from csp_format import ClipFile, CmcFile, CspFormatError, read_animation, read_clip, read_cmc  # noqa: E402
from csp_format import assets  # noqa: E402
from csp_format._sqlite import open_image, quote  # noqa: E402

DATA = Path(__file__).parent / "data"
CASES = int(os.environ.get("CSP_FORMAT_CASES", "150"))


def pages_file(link: str = ".:page0001.clip") -> bytes:
    """A .cmc of one page with this link."""
    connection = sqlite3.connect(":memory:")
    connection.executescript(
        "CREATE TABLE Project(MainId INTEGER, ProjectRootCanvasNode INTEGER, ComicStoryStoryName TEXT);"
        "CREATE TABLE CanvasNode(MainId INTEGER, Type INTEGER, NextIndex INTEGER, FirstChildIndex INTEGER,"
        " SelectedIndex INTEGER, PageFlag INTEGER, LinkPath TEXT, Memo TEXT);"
        "CREATE TABLE ParamScheme(TableName TEXT, LabelName TEXT, Flag INTEGER, LockType INTEGER, LinkTable TEXT);"
        "INSERT INTO Project VALUES (1, 1, 'story'); INSERT INTO CanvasNode VALUES (1, 0, 0, 2, 2, 0, NULL, '');")
    connection.execute("INSERT INTO CanvasNode VALUES (2, 2, 0, 0, 0, 0, ?, '')", (link,))
    connection.commit()
    try:
        return image_of(connection)
    finally:
        connection.close()


def image_of(connection: sqlite3.Connection) -> bytes:
    if hasattr(connection, "serialize"):
        return connection.serialize()
    with tempfile.TemporaryDirectory() as folder:  # Python < 3.11
        path = Path(folder) / "image.sqlite"
        disk = sqlite3.connect(path)
        connection.backup(disk)
        disk.close()
        return path.read_bytes()


def with_database(data: bytes, image: bytes) -> bytes:
    """The .clip ``data`` with another database image."""
    at = 24
    while data[at:at + 8] != b"CHNKSQLi":
        at += 16 + struct.unpack(">Q", data[at + 8:at + 16])[0]
    end = at + 16 + struct.unpack(">Q", data[at + 8:at + 16])[0]
    out = data[:at] + b"CHNKSQLi" + struct.pack(">Q", len(image)) + image + data[end:]
    return out[:8] + struct.pack(">Q", len(out)) + out[16:]


def database_of(data: bytes) -> bytes:
    if not data.startswith(b"CSFCHUNK"):
        return data
    at = 24
    while data[at:at + 8] != b"CHNKSQLi":
        at += 16 + struct.unpack(">Q", data[at + 8:at + 16])[0]
    return data[at + 16:at + 16 + struct.unpack(">Q", data[at + 8:at + 16])[0]]


def break_bytes(data: bytes, rng: random.Random) -> bytes:
    out = bytearray(data)
    for _ in range(rng.randint(1, 5)):
        if out:
            near = min(len(out), 300) if rng.random() < 0.5 else len(out)
            out[rng.randrange(near)] = rng.choice((0xFF, 0, 1, 0x7F, 0x80, rng.randrange(256)))
    if rng.random() < 0.1:
        del out[rng.randrange(len(out) + 1):]
    return bytes(out)


def break_values(data: bytes, rng: random.Random) -> bytes:
    connection = open_image(database_of(data))
    connection.text_factory = bytes
    tables = [row[0].decode() for row in connection.execute("SELECT name FROM sqlite_master WHERE type = 'table'")]
    for _ in range(rng.randint(1, 3)):
        table = rng.choice([t for t in tables if t in ("Layer", "Canvas", "Offscreen", "CanvasNode")]
                           if rng.random() < 0.5 else tables)
        cursor = connection.execute(f"SELECT * FROM {quote(table)}")
        rows = cursor.fetchall()
        if not rows:
            continue
        index = rng.randrange(len(rows))
        column = rng.randrange(len(rows[index]))
        value = rows[index][column]
        changed: object = rng.choice((-1, 0, 1, 2, 256, 1 << 20, 100_000, (1 << 31) - 1, (1 << 63) - 1, -(1 << 63), 1e300, "x"))
        if isinstance(value, bytes) and rng.random() < 0.7:
            changed = break_bytes(value, rng)
        with contextlib.suppress(sqlite3.IntegrityError):  # the same id twice: leave that value
            connection.execute(
                f"UPDATE {quote(table)} SET {quote(cursor.description[column][0])} = ? "
                f"WHERE rowid = (SELECT rowid FROM {quote(table)} LIMIT 1 OFFSET ?)", (changed, index))
    connection.commit()
    image = image_of(connection)
    connection.close()
    return with_database(data, image) if data.startswith(b"CSFCHUNK") else image


def attempt(function, *args):
    """The result, or None when the file is refused as it should be."""
    try:
        return function(*args)
    except CspFormatError:
        return None


def read_everything(data: bytes) -> None:
    clip = attempt(ClipFile, data)
    if clip is None:
        return
    with clip:
        attempt(clip.version_info)
        attempt(clip.preview)
        for layer in clip.iter_layers():
            attempt(clip.layer_pixels_in_box, layer, (0, 0, 64, 64))
            attempt(clip.stored_pixel_boxes, layer)
            attempt(clip.layer_pixels, layer)
            attempt(clip.layer_mask, layer)
            attempt(clip.layer_thumbnail, layer)
            for item in attempt(clip.vector_objects, layer) or []:
                attempt(lambda: (item.points, item.coordinates, item.brush_size, item.brush_styles, item.bbox))
            for block in attempt(clip.text_blocks, layer) or []:
                attempt(lambda: (block.attributes.font, block.attributes.font_size, block.attributes.quad))
        animation = attempt(read_animation, clip)
        if animation is not None:
            attempt(animation.frame_state, clip, 0, 1.0)


def read_pages(data: bytes) -> None:
    work = attempt(CmcFile, data)
    if work is None:
        return
    with work:
        attempt(work.positions)
        attempt(work.version_info)
        for path in attempt(work.page_file_paths, "work") or []:
            assert path.parts[0] == "work" and ".." not in path.parts, path


class BrokenFileTest(unittest.TestCase):
    def cases(self, name: str, data: bytes, read) -> None:
        for case in range(CASES):
            rng = random.Random(case)
            broken = break_values(data, rng) if case % 2 else break_bytes(data, rng)
            try:
                read(broken)
            except Exception as error:
                raise AssertionError(f"{name} case {case}: {type(error).__name__}: {error}") from error

    def test_clip(self):
        for name in ("layers.clip", "anim.clip"):
            self.cases(name, (DATA / name).read_bytes(), read_everything)

    def test_cmc(self):
        self.cases("cmc", pages_file(), read_pages)

    def test_any_bytes_as_assets(self):
        readers = (assets.c2f.chunks, assets.colorset.parse, assets.material.catalog, assets.material.info_list,
                   assets.material.install_map, assets.material.cac_strings, assets.serial.parse, assets.shortcut.parse,
                   assets.shortcut.setting_data, assets.shortcut.modifier_keys, assets.subtool.SubToolDb,
                   assets.subtool.records, assets.subtool.effector, assets.subtool.material_list,
                   assets.subtool.gradation, assets.tar.read)
        starts = (b"", b"\x01\x01\x01\x08typename", b"SLCC\x00\x01", b"\x89C2F\r\n\x1a\n", b"SQLite format 3\x00",
                  b"<?xml version='1.0'?><a>", struct.pack(">I", 8), struct.pack(">I", 12), struct.pack(">I", 40))
        for case in range(CASES * 4):
            rng = random.Random(case)
            data = rng.choice(starts) + bytes(rng.choice((0, 0, 1, 255, rng.randrange(256))) for _ in range(rng.randrange(600)))
            for reader in readers:
                try:
                    attempt(reader, data)
                except Exception as error:
                    raise AssertionError(f"{reader.__module__}.{reader.__name__} case {case}: {error!r}") from error


class BoundaryTest(unittest.TestCase):
    def test_links_stay_inside_the_folder(self):
        for link in (".:..:..:etc:passwd", "../page0001.clip", ".:sub:..:..:x.clip", "..\\x.clip"):
            with CmcFile(pages_file(link)) as work:
                self.assertIsNone(work.pages()[0].relative_path, link)
                with self.assertRaises(CspFormatError):
                    work.page_file_paths("work")
        for link, path in ((".:page0001.clip", "work/page0001.clip"), ("/etc/passwd", "work/etc/passwd"),
                           (".:sub:page0001.clip", "work/sub/page0001.clip")):
            with CmcFile(pages_file(link)) as work:
                self.assertEqual(work.page_file_paths("work"), [Path(path)])

    def test_a_missing_file_is_an_os_error(self):
        with self.assertRaises(FileNotFoundError):
            read_clip("no-such-file.clip")
        with self.assertRaises(FileNotFoundError):
            read_cmc("no-such-file.cmc")

    def test_wrong_arguments_stay_type_errors(self):
        with read_clip(DATA / "layers.clip") as clip, self.assertRaises(TypeError):
            clip.layer_pixels()

    def test_the_cause_is_kept(self):
        data = (DATA / "layers.clip").read_bytes().replace(b"SQLite format 3", b"XQLite format 3")
        with self.assertRaises(CspFormatError) as caught:
            ClipFile(data)
        self.assertIsInstance(caught.exception.__cause__, sqlite3.Error)


if __name__ == "__main__":
    unittest.main()
