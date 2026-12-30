"""Run with Python matching the DLL architecture. No third-party modules."""
import ctypes as ct
from pathlib import Path
import sys
import wave


class Voice(ct.Structure):
    _fields_ = [(name, ct.c_float) for name in ("pitch", "speed", "mouth", "throat")]
    _fields_.append(("sing", ct.c_uint32))


def synthesize(library, text, preset="Classic Toy"):
    if "\0" in text:
        raise ValueError("Embedded NUL in text")
    dll = ct.CDLL(str(Path(library).resolve(strict=True)))

    def function(name, result, *args):
        f = getattr(dll, name)
        f.restype, f.argtypes = result, args
        return f

    if function("vv_abi_version", ct.c_uint32)() != 1:
        raise RuntimeError("Unsupported VintageVoice ABI")
    count = function("vv_preset_count", ct.c_uint32)()
    name = function("vv_preset_name", ct.c_char_p, ct.c_uint32)
    load = function("vv_preset", ct.c_int32, ct.c_uint32, ct.POINTER(Voice))
    render = function("vv_synthesize", ct.c_void_p, ct.c_char_p, ct.POINTER(Voice))
    samples = function("vv_samples", ct.c_void_p, ct.c_void_p, ct.POINTER(ct.c_size_t))
    message = function("vv_message", ct.c_char_p, ct.c_void_p)
    free = function("vv_free", None, ct.c_void_p)
    rate = function("vv_sample_rate", ct.c_uint32)()
    index = next((i for i in range(count) if name(i) == preset.encode("utf-8")), None)
    voice = Voice()
    if index is None or not load(index, ct.byref(voice)):
        raise ValueError(f"Unknown preset: {preset}")
    result = render(text.encode("utf-8"), ct.byref(voice))
    if not result:
        raise RuntimeError("No result")
    try:
        length = ct.c_size_t()
        ptr = samples(result, ct.byref(length))
        detail = message(result).decode("utf-8")
        if not ptr or not length.value:
            raise ValueError(detail)
        return rate, ct.string_at(ptr, length.value * 2), detail
    finally:
        free(result)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit('Usage: python example.py output.wav "Hello world!"')
    path = Path(__file__).resolve().parent / "VintageVoice" / "vintagevoice_engine.dll"
    rate, pcm, warning = synthesize(path, sys.argv[2])
    if warning:
        print(warning, file=sys.stderr)
    with open(sys.argv[1], "xb") as file, wave.open(file, "wb") as wav:
        wav.setparams((1, 2, rate, 0, "NONE", ""))
        wav.writeframes(pcm)
