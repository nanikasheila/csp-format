"""Open an SQLite database image in memory."""
from __future__ import annotations

import os
import sqlite3
import tempfile


def open_image(image: bytes) -> sqlite3.Connection:
    """An in-memory connection (through a temporary file before Python 3.11)."""
    connection = sqlite3.connect(":memory:")
    try:
        if hasattr(connection, "deserialize"):
            connection.deserialize(image)
        else:  # pragma: no cover - Python < 3.11
            handle, name = tempfile.mkstemp(suffix=".sqlite")
            try:
                with os.fdopen(handle, "wb") as file:
                    file.write(image)
                source = sqlite3.connect(name)
                try:
                    source.backup(connection)
                finally:
                    source.close()
            finally:
                os.unlink(name)
    except BaseException:
        connection.close()
        raise
    return connection


def quote(name: str) -> str:
    """A table or column name for an SQL text."""
    return '"' + name.replace('"', '""') + '"'
