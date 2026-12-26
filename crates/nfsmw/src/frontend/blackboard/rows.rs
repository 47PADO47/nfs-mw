//! A picture made row by row on a few threads, so that the board is on the wall before anybody sees it.

/// The most threads one picture is made on. The game goes on beside it, on the menus and on the road.
const MOST: usize = 4;
/// A picture of fewer values is made on the thread that asks.
const SMALL: usize = 1 << 16;

fn threads(values: usize) -> usize {
    if values < SMALL {
        return 1;
    }
    std::thread::available_parallelism().map_or(1, |cores| (cores.get() / 4).clamp(1, MOST))
}

/// Calls `make` with every row of `out` (`width` values each) and its number, on several threads. The rows come out the
/// same whatever the number of threads is.
pub fn rows<T: Send>(out: &mut [T], width: usize, make: impl Fn(usize, &mut [T]) + Sync) {
    let run = |first: usize, band: &mut [T]| {
        for (i, row) in band.chunks_mut(width).enumerate() {
            make(first + i, row);
        }
    };
    let threads = threads(out.len());
    if threads == 1 {
        return run(0, out);
    }
    let band = (out.len() / width).div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        for (i, part) in out.chunks_mut(band * width).enumerate() {
            let run = &run;
            scope.spawn(move || run(i * band, part));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_is_made_once_with_its_own_number() {
        for (width, height) in [(7, 5), (512, 301)] {
            let mut out = vec![0_usize; width * height];
            rows(&mut out, width, |y, row| row.iter_mut().enumerate().for_each(|(x, value)| *value += y * width + x));
            assert!(out.iter().enumerate().all(|(i, value)| i == *value));
        }
    }
}
