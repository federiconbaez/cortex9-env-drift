"""Worker. Ejemplo de uso: os.getenv("DECOY_DOCSTRING")."""
import os
from os import environ


class Cfg:
    environ = {"DECOY_SELF": "x"}

    def read(self):
        return self.environ["DECOY_SELF"]


def main(name: str) -> None:
    redis = os.environ["REDIS_URL"]
    bucket = environ.get("S3_BUCKET")
    level = os.getenv("LOG_LEVEL", "info")
    extra = os.getenv(name)  # os.getenv("DECOY_COMMENT")
    os.environ["CHILD_ONLY"] = "1"
    print(redis, bucket, level, extra, r'os.environ["DECOY_RAW_PY"]')
