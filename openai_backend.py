"""A user-selected OpenAI Chat Completions endpoint."""
import http.client
import json
from urllib.parse import urlsplit

from redaction import SCHEMA, SYSTEM


class OpenAIEndpoint:
    def __init__(self, endpoint, model, key, *, structured=False):
        self.model = model.strip()
        self.structured = structured
        self.key = key.strip()
        url = urlsplit(endpoint.strip())
        if (url.scheme not in ("http", "https") or not url.hostname or url.username is not None
                or url.fragment or not self.model or url.port == 0):
            raise ValueError("Gib eine HTTP(S)-URL ohne Zugangsdaten und einen Modellnamen an.")
        if any(char in self.key for char in "\r\n"):
            raise ValueError("Der API-Schlüssel enthält einen Zeilenumbruch.")
        self.url = url
        self.origin = f"{url.scheme}://{url.netloc}"
        path = url.path.rstrip("/")
        if not path.endswith("/chat/completions"):
            path = (path or "/v1") + "/chat/completions"
        self.path = path + (f"?{url.query}" if url.query else "")

    def detect(self, content):
        headers = {"Content-Type": "application/json", "Accept": "application/json"}
        if self.key:
            headers["Authorization"] = f"Bearer {self.key}"
        payload = {
            "model": self.model,
            "stream": False,
            "messages": [
                {"role": "system", "content": SYSTEM + ' Das Format lautet {"stellen":["wörtliche Fundstelle"]}.'},
                {"role": "user", "content": json.dumps({"dokument": content}, ensure_ascii=False)},
            ],
        }
        if self.structured:
            payload.update({
                "temperature": 0,
                "max_tokens": 1100,
                "response_format": {"type": "json_schema", "json_schema": {
                    "name": "redactions", "strict": True, "schema": SCHEMA,
                }},
            })
        connect = http.client.HTTPSConnection if self.url.scheme == "https" else http.client.HTTPConnection
        connection = connect(self.url.hostname, self.url.port, timeout=300)
        try:
            connection.request("POST", self.path, json.dumps(payload), headers)
            response = connection.getresponse()
            if response.status != 200:
                raise RuntimeError(f"Der eigene Endpunkt meldet HTTP {response.status}.")
            data = response.read(2_000_001)
            if len(data) > 2_000_000:
                raise RuntimeError("Die Antwort des eigenen Endpunkts ist zu groß.")
        except (OSError, http.client.HTTPException) as exc:
            raise RuntimeError(f"Der eigene Endpunkt {self.origin} antwortet nicht.") from exc
        finally:
            connection.close()
        try:
            choice = json.loads(data)["choices"][0]
            if choice.get("finish_reason") in ("length", "content_filter"):
                raise RuntimeError("Der eigene Endpunkt hat keine vollständige Antwort geliefert.")
            text = choice["message"]["content"].strip()
            if text.startswith("```") and text.endswith("```"):
                text = text.split("\n", 1)[1][:-3].strip()
            terms = json.loads(text)["stellen"]
            if not isinstance(terms, list) or not all(isinstance(s, str) and s.strip() for s in terms):
                raise ValueError()
        except (ValueError, KeyError, TypeError, IndexError, AttributeError) as exc:
            raise RuntimeError("Der eigene Endpunkt hat keine gültige JSON-Liste mit Fundstellen geliefert.") from exc
        return terms
