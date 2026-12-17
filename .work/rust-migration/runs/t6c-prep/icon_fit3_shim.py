"""从 ``icon-fit3.py`` 里借用的三个函数（文件名带数字，不能直接 import）。"""

from __future__ import annotations

import importlib.util
from pathlib import Path

_spec = importlib.util.spec_from_file_location("icon_fit3", Path(__file__).resolve().parent / "icon-fit3.py")
_module = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_module)
patch = _module.patch
raster = _module.raster
length = _module.length
