"""Erzeugt das Handschrift-Modell für Schwest (ONNX, int8, etwa 63 MB) nach src-tauri/resources/ocr/hand.

Quelle: EpsilonGreedy/TrOCR_small_german_handwritten (Hugging Face, AFL-3.0), abgeleitet von
microsoft/trocr-small-handwritten (MIT), feinabgestimmt auf fhswf/german_handwriting.

Braucht einmalig (nur zum Erzeugen, nicht zur Laufzeit): pip install torch transformers onnx onnxruntime sentencepiece
Aufruf: python scripts/export_hand_model.py [--out ORDNER]
"""
import json
import sys
import tempfile
from pathlib import Path
from urllib.request import urlretrieve

REPO = "EpsilonGreedy/TrOCR_small_german_handwritten"
FILES = ["config.json", "generation_config.json", "preprocessor_config.json", "processor_config.json",
         "sentencepiece.bpe.model", "special_tokens_map.json", "tokenizer.json", "tokenizer_config.json", "model.safetensors"]
DEFAULT_OUT = Path(__file__).resolve().parent.parent / "src-tauri" / "resources" / "ocr" / "hand"


def main():
    out = Path(sys.argv[sys.argv.index("--out") + 1]) if "--out" in sys.argv else DEFAULT_OUT
    out.mkdir(parents=True, exist_ok=True)
    import torch
    from onnxruntime.quantization import QuantType, quantize_dynamic
    from transformers import VisionEncoderDecoderModel

    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        for name in FILES:
            urlretrieve(f"https://huggingface.co/{REPO}/resolve/main/{name}", tmp / name)
        model = VisionEncoderDecoderModel.from_pretrained(tmp).eval()

        class Encoder(torch.nn.Module):
            def __init__(self, e):
                super().__init__()
                self.e = e

            def forward(self, pixel_values):
                return self.e(pixel_values=pixel_values).last_hidden_state

        class Decoder(torch.nn.Module):
            def __init__(self, d):
                super().__init__()
                self.d = d

            def forward(self, input_ids, encoder_hidden_states):
                return self.d(input_ids=input_ids, encoder_hidden_states=encoder_hidden_states, use_cache=False).logits

        pixels = torch.randn(1, 3, 384, 384)
        with torch.no_grad():
            hidden = Encoder(model.encoder)(pixels)
            torch.onnx.export(Encoder(model.encoder), (pixels,), str(tmp / "encoder-fp32.onnx"), input_names=["pixel_values"],
                              output_names=["hidden"], opset_version=17, dynamo=False)
            ids = torch.tensor([[0, 5, 6]])
            torch.onnx.export(Decoder(model.decoder), (ids, hidden), str(tmp / "decoder-fp32.onnx"),
                              input_names=["input_ids", "encoder_hidden_states"], output_names=["logits"],
                              dynamic_axes={"input_ids": {1: "t"}, "logits": {1: "t"}}, opset_version=17, dynamo=False)
        for part in ("encoder", "decoder"):
            quantize_dynamic(str(tmp / f"{part}-fp32.onnx"), str(out / f"{part}.onnx"), weight_type=QuantType.QInt8)
        vocab = [piece for piece, _ in json.loads((tmp / "tokenizer.json").read_text())["model"]["vocab"]]
        (out / "vocab.txt").write_text("\n".join(vocab) + "\n", encoding="utf-8")
        (out / "LICENSE-hand-model.txt").write_text(
            f"Modell: {REPO} (Hugging Face), Lizenz AFL-3.0 (Academic Free License 3.0).\n"
            "Abgeleitet von microsoft/trocr-small-handwritten (MIT), feinabgestimmt auf fhswf/german_handwriting.\n"
            "Hier in ONNX umgewandelt und auf int8 quantisiert. Lizenztext: https://opensource.org/license/afl-3-0-php\n",
            encoding="utf-8")
    print("Fertig:", *sorted(f"{p.name} ({p.stat().st_size // 1_000_000} MB)" for p in out.iterdir()), sep="\n  ")


if __name__ == "__main__":
    main()
