//! Whether a model that did not come is fetched again by itself.

use super::store::StoreError;

/// So often may what had come be lost. That can be all of the model each time,
/// and some pay their line by the gigabyte: what no waiting cures would go on
/// until nothing is left of it.
const MOST: u32 = 3;

/// Of one model, since the program began.
#[derive(Debug, Default)]
pub struct Tries {
    lost: u32,
}

impl Tries {
    /// It did not come. `false`: it comes again only if they ask for it, and
    /// then once for each time that they do.
    pub fn goes_on(&mut self, why: &StoreError) -> bool {
        if !matches!(why, StoreError::Lost(_)) {
            return true;
        }
        self.lost += 1;
        self.lost < MOST
    }
}

#[cfg(test)]
mod tests {
    use dardo_kernel::SpeechError;

    use super::*;

    #[test]
    fn what_no_waiting_cures_has_an_end() {
        let wrong = || StoreError::Lost(Box::new(StoreError::Unexpected("a.onnx")));
        let mut tries = Tries::default();
        for _ in 0..100 {
            assert!(tries.goes_on(&StoreError::Download(SpeechError::Network)));
        }
        assert_eq!([(); 3].map(|()| tries.goes_on(&wrong())), [true, true, false]);
        // They asked for it, and the network was not there. Then it was.
        assert!(tries.goes_on(&StoreError::Download(SpeechError::TimedOut)));
        assert!(!tries.goes_on(&wrong()), "once each time");
    }
}
