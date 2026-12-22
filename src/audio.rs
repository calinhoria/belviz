//! The desktop player's sound output. Not part of the library.
use belviz::sound::{analyzer, Frame};
use rodio::{Decoder, OutputStream, Sink, Source};
use std::{
    sync::mpsc::{sync_channel, Receiver, SyncSender},
    time::Duration,
};
const N: usize = 2048;
const HOP: usize = 512;
struct Tap<S> {
    src: S,
    tx: SyncSender<[[f32; N]; 2]>,
    samples: [[f32; N]; 2],
    i: usize,
}
impl<S: Source<Item = f32>> Iterator for Tap<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let v = self.src.next()?;
        let c = self.src.channels() as usize;
        let channel = self.i % c;
        if channel < 2 {
            self.samples[channel][self.i / c] = v;
        }
        if c == 1 {
            self.samples[1][self.i] = v;
        }
        self.i += 1;
        if self.i == N * c {
            let _ = self.tx.try_send(self.samples);

            for channel in &mut self.samples {
                channel.copy_within(HOP.., 0);
            }
            self.i = (N - HOP) * c;
        }
        Some(v)
    }
}
impl<S: Source<Item = f32>> Source for Tap<S> {
    fn current_frame_len(&self) -> Option<usize> {
        self.src.current_frame_len()
    }
    fn channels(&self) -> u16 {
        self.src.channels()
    }
    fn sample_rate(&self) -> u32 {
        self.src.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.src.total_duration()
    }
    fn try_seek(&mut self, to: Duration) -> Result<(), rodio::source::SeekError> {
        self.src.try_seek(to)?;
        self.samples = [[0.; N]; 2];
        self.i = (N - HOP) * self.src.channels() as usize;
        Ok(())
    }
}
pub struct Player {
    pub sink: Sink,
    _stream: OutputStream,
    rx: Receiver<Frame>,
}
impl Player {
    pub fn open(path: &str) -> anyhow::Result<Self> {
        let src = Decoder::new(std::io::BufReader::new(std::fs::File::open(path)?))?
            .convert_samples::<f32>();
        let rate = src.sample_rate();
        let (stream, handle) = OutputStream::try_default()?;
        let sink = Sink::try_new(&handle)?;
        let (tx, pcm) = sync_channel::<[[f32; N]; 2]>(4);
        let (out, rx) = sync_channel(4);
        std::thread::spawn(move || {
            let mut analyze = analyzer(rate);
            while let Ok(block) = pcm.recv() {
                let mono = std::array::from_fn(|i| (block[0][i] + block[1][i]) * 0.5);
                let bands = analyze(mono);
                let channels = if block[0] == block[1] {
                    [bands; 2]
                } else {
                    [analyze(block[0]), analyze(block[1])]
                };
                let _ = out.try_send(Frame {
                    bands,
                    pcm: mono,
                    stereo: Some(belviz::Stereo {
                        pcm: block,
                        bands: channels,
                    }),
                });
            }
        });
        let start = (N - HOP) * src.channels() as usize;
        sink.append(Tap {
            src,
            tx,
            samples: [[0.; N]; 2],
            i: start,
        });
        Ok(Self {
            sink,
            _stream: stream,
            rx,
        })
    }
    pub fn latest(&self) -> Option<Frame> {
        self.rx.try_iter().last()
    }
}
