use super::*;
#[test]
#[ignore]
fn look() {
    let out = PathBuf::from(std::env::var("GRAZE_OUT").unwrap());
    let gpu = gpu().unwrap();
    let ids: Vec<u32> = (1..=6).collect();
    let mut after = grazing::herd(&gpu, &ids, 2.);
    let mut before = grazing::herd(&gpu, &ids, 2.);
    for n in 0..34 {
        let t = 0.5 + n as f32;
        after(t, &[])
            .save(out.join(format!("after-{n:03}.png")))
            .unwrap();
        before(t, &ids)
            .save(out.join(format!("before-{n:03}.png")))
            .unwrap();
    }
}
/// The same late scene twice, one without the grazing, taking turns.
#[test]
#[ignore]
fn cost() {
    let folder = PathBuf::from(std::env::var("LEGATUM_BOARD").unwrap());
    let gpu = gpu().unwrap();
    let (d, q) = (&gpu.device, &gpu.queue);
    let size = [2880, 1800];
    let target = gpu.target(size).create_view(&Default::default());
    let mut boards = ["1", "0", "1"].map(|off| {
        unsafe { std::env::set_var("GRAZE_OFF", off) };
        let mut b = packets(&gpu, &folder);
        b.set_view([1700., 700.], 1.25, 50., 0., [1440., 900.])
            .unwrap();
        b
    });
    // Off, on, and off again for the noise.
    let mut times: [Vec<[f64; 2]>; 3] = Default::default();
    for n in 0..260 {
        for k in 0..3 {
            let k = (k + n) % 3;
            let start = Instant::now();
            boards[k].draw(d, q, &target, size, 1. + n as f32 * 0.13);
            let sent = Instant::now();
            d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            if n >= 60 {
                times[k].push([sent - start, start.elapsed()].map(|t| t.as_secs_f64() * 1000.));
            }
        }
    }
    for (name, mut t) in ["off", "on", "off again"].into_iter().zip(times) {
        for (what, i) in [("cpu", 0), ("whole frame", 1)] {
            t.sort_by(|a, b| a[i].total_cmp(&b[i]));
            let at = |p: usize| t[t.len() * p / 100][i];
            println!(
                "{name:10} {what:12} median {:.3} p90 {:.3} ms",
                at(50),
                at(90)
            );
        }
    }
}
