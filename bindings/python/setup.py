# SPDX-License-Identifier: MPL-2.0
# Motor ctypes ile yüklenir; paket Python sürümüne değil, işletim sistemine bağlıdır.
import os

from setuptools import setup
from setuptools.command.bdist_wheel import bdist_wheel


class Wheel(bdist_wheel):
    def finalize_options(self):
        super().finalize_options()
        self.root_is_pure = False

    def get_tag(self):
        return "py3", "none", os.environ["RAPIDO_PLATFORM"]


setup(version=os.environ.get("RAPIDO_VERSION", "0.0.0"), cmdclass={"bdist_wheel": Wheel})
