//! Standalone bridge to the selected checkout. Copy texture.rs beside this
//! file at build time. No Cargo project, guest files or driver hooks required.
#[allow(dead_code)]
mod texture;
use texture::{Desc, Dimension, Layout, Swizzle};

#[unsafe(no_mangle)]
pub unsafe extern "C" fn make_layout(n: u32, axes: *mut u32) -> *mut Layout {
    let layout = Layout::new(&Desc {
        dimension: Dimension::Tex2d, width: n * 4, height: n * 4, depth: 1, mips: 1,
        element_bytes: 16, block: 4, samples: 1, swizzle: Swizzle::SW_64KB_S,
    }).unwrap();
    assert_eq!(layout.size, u64::from(n) * u64::from(n) * 16);
    let a = unsafe { std::slice::from_raw_parts_mut(axes, n as usize * 2) };
    for i in 0..n {
        a[i as usize] = (layout.offset(0, i, 0, 0).unwrap() / 16) as u32;
        a[(n + i) as usize] = (layout.offset(0, 0, i, 0).unwrap() / 16) as u32;
    }
    Box::into_raw(Box::new(layout))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn linearize(l: *const Layout, n: usize, src: *const u8, dst: *mut u8) {
    let bytes = n * n * 16;
    unsafe {
        (*l).detile(std::slice::from_raw_parts(src, bytes), 0, 0,
            std::slice::from_raw_parts_mut(dst, bytes), n * 16, bytes).unwrap();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn free_layout(l: *mut Layout) {
    drop(unsafe { Box::from_raw(l) });
}

// Same backend and window as the file path in victory-hle. One complete
// synthetic zlib stream, with an already sized CPU destination.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn unpack(src: *const u8, count: usize, dst: *mut u8, bytes: usize) {
    thread_local! {
        static DEC: std::cell::RefCell<zlib_rs::Inflate> =
            std::cell::RefCell::new(zlib_rs::Inflate::new(true, 15));
    }
    DEC.with_borrow_mut(|d| {
        d.reset(true);
        let input = unsafe { std::slice::from_raw_parts(src, count) };
        let output = unsafe { std::slice::from_raw_parts_mut(dst, bytes) };
        let mut status = d.decompress(input, output, zlib_rs::InflateFlush::NoFlush);
        if matches!(status, Ok(zlib_rs::Status::Ok)) && d.total_out() as usize == bytes {
            let used = d.total_in() as usize;
            status = d.decompress(&input[used..], &mut [0], zlib_rs::InflateFlush::NoFlush);
        }
        assert!(matches!(status, Ok(zlib_rs::Status::StreamEnd)));
        assert_eq!(d.total_out() as usize, bytes);
        assert_eq!(d.total_in() as usize, count);
    });
}
