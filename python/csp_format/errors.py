"""Errors raised by the reader."""
from __future__ import annotations

import functools
import sqlite3
import struct
import zlib
from typing import Callable, ParamSpec, TypeVar

P = ParamSpec("P")
T = TypeVar("T")


class CspFormatError(Exception):
    """The file is not a valid CLIP STUDIO PAINT file, or uses a layout this reader does not know."""


#: What reading broken data can raise besides :class:`CspFormatError`.
_BROKEN = (struct.error, zlib.error, sqlite3.Error, ArithmeticError, AttributeError, LookupError, MemoryError,
           RecursionError, TypeError, ValueError)


def reads(function: Callable[P, T]) -> Callable[P, T]:
    """Make a function that reads file data raise only :class:`CspFormatError` on broken data.

    The first error stays as ``__cause__``. ``OSError`` (no such file) and
    calls with the wrong arguments are left as they are.
    """
    @functools.wraps(function)
    def wrapper(*args: P.args, **kwargs: P.kwargs) -> T:
        try:
            return function(*args, **kwargs)
        except _BROKEN as error:
            if error.__traceback__ is None or error.__traceback__.tb_next is None:
                raise  # the call itself: wrong arguments
            raise CspFormatError(f"broken file: {type(error).__name__}: {error}") from error
    return wrapper
