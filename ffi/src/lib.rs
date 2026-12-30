//! C ABI. An opaque result owns the audio and diagnostic until vv_free.
use engine::{PRESETS, Voice};
use std::ffi::{CStr, CString, c_char};
use std::sync::LazyLock;

#[repr(C)]
pub struct VvVoice {
    pitch: f32,
    speed: f32,
    mouth: f32,
    throat: f32,
    sing: u32,
}

pub struct VvResult {
    samples: Vec<i16>,
    message: CString,
}

/// Stable C layout revision, independent of the product version.
#[unsafe(no_mangle)]
pub extern "C" fn vv_abi_version() -> u32 {
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn vv_version() -> *const c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast()
}

#[unsafe(no_mangle)]
pub extern "C" fn vv_sample_rate() -> u32 {
    engine::RATE
}

#[unsafe(no_mangle)]
pub extern "C" fn vv_preset_count() -> u32 {
    PRESETS.len() as u32
}

#[unsafe(no_mangle)]
pub extern "C" fn vv_preset_name(index: u32) -> *const c_char {
    static NAMES: LazyLock<Vec<CString>> =
        LazyLock::new(|| PRESETS.iter().map(|p| CString::new(p.0).unwrap()).collect());
    NAMES
        .get(index as usize)
        .map_or(std::ptr::null(), |name| name.as_ptr())
}

/// # Safety
/// A non-null out must point to a writable VvVoice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vv_preset(index: u32, out: *mut VvVoice) -> i32 {
    let Some(v) = Voice::preset(index as usize) else {
        return 0;
    };
    if out.is_null() {
        return 0;
    }
    unsafe {
        out.write(VvVoice {
            pitch: v.pitch,
            speed: v.speed,
            mouth: v.mouth,
            throat: v.throat,
            sing: v.sing.into(),
        });
    }
    1
}

/// # Safety
/// text must be a NUL-terminated UTF-8 string and voice must be readable.
/// Release each non-null result exactly once with vv_free.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vv_synthesize(
    text: *const c_char,
    voice: *const VvVoice,
) -> *mut VvResult {
    if text.is_null() || voice.is_null() {
        return std::ptr::null_mut();
    }
    let result = std::panic::catch_unwind(|| {
        let text = unsafe { CStr::from_ptr(text) }
            .to_str()
            .map_err(|e| e.to_string())?;
        let v = unsafe { &*voice };
        if v.sing > 1 {
            return Err("sing must be 0 or 1".into());
        }
        Voice {
            pitch: v.pitch,
            speed: v.speed,
            mouth: v.mouth,
            throat: v.throat,
            sing: v.sing != 0,
        }
        .synthesize_with_report(text)
    })
    .unwrap_or_else(|_| Err("VintageVoice synthesis failed".into()));
    let (samples, message) = match result {
        Ok(speech) => (speech.pcm, speech.warning.unwrap_or_default()),
        Err(error) => (vec![], error),
    };
    Box::into_raw(Box::new(VvResult {
        samples,
        message: CString::new(message).unwrap_or_default(),
    }))
}

/// # Safety
/// result must be live or null. len must be writable. Do not retain samples after vv_free.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vv_samples(result: *const VvResult, len: *mut usize) -> *const i16 {
    if len.is_null() {
        return std::ptr::null();
    }
    unsafe {
        len.write(0);
    }
    let Some(r) = (unsafe { result.as_ref() }) else {
        return std::ptr::null();
    };
    if r.samples.is_empty() {
        return std::ptr::null();
    }
    unsafe {
        len.write(r.samples.len());
    }
    r.samples.as_ptr()
}

/// # Safety
/// result must be live or null. Do not retain the message after vv_free.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vv_message(result: *const VvResult) -> *const c_char {
    unsafe { result.as_ref() }.map_or(std::ptr::null(), |r| r.message.as_ptr())
}

/// # Safety
/// result must be null or a previously unfreed return value of vv_synthesize.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vv_free(result: *mut VvResult) {
    if !result.is_null() {
        drop(unsafe { Box::from_raw(result) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr;

    // Exercise only the public ABI. Keep the two buffers live until checked.
    fn synth(text: &CStr, voice: &VvVoice) -> (Vec<i16>, String) {
        unsafe {
            let result = vv_synthesize(text.as_ptr(), voice);
            assert!(!result.is_null());
            let mut n = usize::MAX;
            let data = vv_samples(result, &mut n);
            assert_eq!(data.is_null(), n == 0);
            let audio = if n == 0 {
                Vec::new()
            } else {
                std::slice::from_raw_parts(data, n).to_vec()
            };
            let detail = CStr::from_ptr(vv_message(result))
                .to_str()
                .unwrap()
                .to_owned();
            vv_free(result);
            (audio, detail)
        }
    }

    fn preset(i: u32) -> VvVoice {
        let mut v = std::mem::MaybeUninit::uninit();
        unsafe {
            assert_eq!(vv_preset(i, v.as_mut_ptr()), 1);
            v.assume_init()
        }
    }

    #[test]
    fn version_and_all_presets() {
        assert_eq!(vv_abi_version(), 1);
        assert_eq!(
            unsafe { CStr::from_ptr(vv_version()) }.to_str().unwrap(),
            engine::VERSION
        );
        assert_eq!(vv_sample_rate(), 24000);
        let names = [
            "Deep Core",
            "Classic Toy",
            "Terminal",
            "VintageVoice",
            "Luna",
            "Alice",
            "Pixel",
        ];
        assert_eq!(vv_preset_count() as usize, names.len());
        for (i, name) in names.into_iter().enumerate() {
            let p = preset(i as u32);
            assert_eq!(
                unsafe { CStr::from_ptr(vv_preset_name(i as u32)) }
                    .to_str()
                    .unwrap(),
                name
            );
            let (pcm, warning) = synth(c"Алло!", &p);
            assert!(warning.is_empty());
            assert!(pcm == Voice::preset(i).unwrap().synthesize("Алло!").unwrap());
        }
    }

    #[test]
    fn nulls_and_invalid_parameters() {
        let mut v = preset(1);
        unsafe {
            assert!(vv_preset_name(7).is_null());
            assert_eq!(vv_preset(u32::MAX, &mut v), 0);
            assert_eq!(v.pitch, 90.);
            assert_eq!(vv_preset(1, ptr::null_mut()), 0);
            assert!(vv_synthesize(ptr::null(), &v).is_null());
            assert!(vv_synthesize(c"x".as_ptr(), ptr::null()).is_null());
            let mut n = 1;
            assert!(vv_samples(ptr::null(), &mut n).is_null());
            assert_eq!(n, 0);
            assert!(vv_message(ptr::null()).is_null());
            vv_free(ptr::null_mut());
        }
        let failed = |text: &CStr, v: &VvVoice| {
            let (pcm, error) = synth(text, v);
            assert!(pcm.is_empty() && !error.is_empty());
        };
        failed(c"", &v);
        failed(c"\xff", &v);
        failed(
            c"тест",
            &VvVoice {
                sing: 2,
                ..preset(1)
            },
        );
        failed(
            c"тест",
            &VvVoice {
                pitch: f32::NAN,
                ..preset(1)
            },
        );
        failed(
            c"тест",
            &VvVoice {
                speed: 0.,
                ..preset(1)
            },
        );
        failed(
            c"тест",
            &VvVoice {
                mouth: 2.,
                ..preset(1)
            },
        );
        failed(
            c"тест",
            &VvVoice {
                throat: 0.,
                ..preset(1)
            },
        );
    }

    #[test]
    fn results_are_independent_and_warnings_preserve_audio() {
        let v = preset(1);
        unsafe {
            let a = vv_synthesize(c"Алло★".as_ptr(), &v);
            assert!(!a.is_null());
            assert!(vv_samples(a, ptr::null_mut()).is_null());
            let (expected, warning) = synth(c"Алло", &v);
            assert!(warning.is_empty());
            let mut n = 0;
            let data = vv_samples(a, &mut n);
            assert!(!data.is_null() && n == expected.len());
            assert!(std::slice::from_raw_parts(data, n) == expected);
            assert!(
                CStr::from_ptr(vv_message(a))
                    .to_str()
                    .unwrap()
                    .contains('★')
            );
            vv_free(a);
        }
    }
}
