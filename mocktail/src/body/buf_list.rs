#![allow(dead_code)]
use std::collections::{vec_deque, VecDeque};

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::body::BodyAction;

#[derive(Default, Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct BufList {
    bufs: VecDeque<BodyAction>,
}

impl BufList {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.bufs.is_empty()
    }

    pub fn len(&self) -> usize {
        self.bufs.len()
    }

    pub fn push(&mut self, action: BodyAction) {
        self.bufs.push_back(action);
    }

    pub fn pop(&mut self) -> Option<BodyAction> {
        self.bufs.pop_front()
    }

    pub fn as_bytes(&mut self) -> Bytes {
        self.copy_to_bytes(self.remaining())
    }

    pub fn iter(&self) -> vec_deque::Iter<'_, BodyAction> {
        self.bufs.iter()
    }
}

impl Buf for BufList {
    fn remaining(&self) -> usize {
        self.bufs
            .iter()
            .filter_map(|action| match action {
                BodyAction::Bytes(buf) => Some(buf.remaining()),
                BodyAction::Delay(_) => None,
            })
            .sum()
    }

    fn chunk(&self) -> &[u8] {
        self.bufs
            .iter()
            .find_map(|action| match action {
                BodyAction::Bytes(buf) => Some(buf.chunk()),
                BodyAction::Delay(_) => None,
            })
            .unwrap_or_default()
    }

    fn advance(&mut self, mut cnt: usize) {
        while cnt > 0 {
            let front = &mut self.bufs[0];
            match front {
                BodyAction::Bytes(buf) => {
                    let rem = buf.remaining();
                    if rem > cnt {
                        buf.advance(cnt);
                        return;
                    } else {
                        buf.advance(rem);
                        cnt -= rem;
                    }
                }
                BodyAction::Delay(_) => {
                    // Skip delays when advancing
                }
            }
            self.bufs.pop_front();
        }
    }

    fn chunks_vectored<'a>(&'a self, dst: &mut [std::io::IoSlice<'a>]) -> usize {
        if dst.is_empty() {
            return 0;
        }
        let mut vecs = 0;
        for action in &self.bufs {
            if let BodyAction::Bytes(buf) = action {
                vecs += buf.chunks_vectored(&mut dst[vecs..]);
                if vecs == dst.len() {
                    break;
                }
            }
        }
        vecs
    }

    fn copy_to_bytes(&mut self, len: usize) -> Bytes {
        // Skip any leading delays
        while matches!(self.bufs.front(), Some(BodyAction::Delay(_))) {
            self.bufs.pop_front();
        }

        match self.bufs.front_mut() {
            Some(BodyAction::Bytes(front)) if front.remaining() == len => {
                let b = front.copy_to_bytes(len);
                self.bufs.pop_front();
                b
            }
            Some(BodyAction::Bytes(front)) if front.remaining() > len => front.copy_to_bytes(len),
            _ => {
                let rem = self.remaining();
                let mut buf = BytesMut::with_capacity(len);
                if rem == len {
                    buf.put(self);
                } else {
                    buf.put(self.take(len));
                }
                buf.freeze()
            }
        }
    }
}

impl IntoIterator for BufList {
    type Item = BodyAction;

    type IntoIter = vec_deque::IntoIter<Self::Item>;

    fn into_iter(self) -> Self::IntoIter {
        self.bufs.into_iter()
    }
}

impl FromIterator<BodyAction> for BufList {
    fn from_iter<T: IntoIterator<Item = BodyAction>>(iter: T) -> Self {
        let bufs = iter.into_iter().collect::<VecDeque<_>>();
        Self { bufs }
    }
}

impl FromIterator<Bytes> for BufList {
    fn from_iter<T: IntoIterator<Item = Bytes>>(iter: T) -> Self {
        let bufs = iter
            .into_iter()
            .map(BodyAction::Bytes)
            .collect::<VecDeque<_>>();
        Self { bufs }
    }
}

impl From<Bytes> for BufList {
    fn from(value: Bytes) -> Self {
        let mut bufs = BufList::new();
        bufs.push(BodyAction::Bytes(value));
        bufs
    }
}

impl From<Vec<u8>> for BufList {
    fn from(value: Vec<u8>) -> Self {
        let mut bufs = BufList::new();
        bufs.push(BodyAction::Bytes(value.into()));
        bufs
    }
}
