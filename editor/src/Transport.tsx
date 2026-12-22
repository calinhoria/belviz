import { Music, Pause, Play, Volume2, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { call } from "./api";
import { fail, useStore } from "./store";
import { Button, IconButton, Slider } from "./ui";

export const clock = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
export const openSong = () => void call("open_song", { path: null }).catch(fail);

export function Transport() {
  const song = useStore((s) => s.song);
  const [volume, setVolume] = useState(1);
  const [to, setTo] = useState<number | null>(null);
  const released = useRef(false);
  // Keep the thumb where it was dropped until the player reports from there.
  useEffect(() => {
    if (released.current) {
      released.current = false;
      setTo(null);
    }
  }, [song]);
  if (!song.open) {
    return (
      <div className="flex items-center gap-2">
        <span className="text-soft">Playing a test beat</span>
        <Button onClick={openSong}>
          <Music className="size-4" /> Open a song
        </Button>
      </div>
    );
  }
  const length = song.duration ?? 0;
  const at = to ?? Math.min(song.position, length || Number.POSITIVE_INFINITY);
  return (
    <div className="flex min-w-0 items-center gap-2">
      <IconButton label={song.playing ? "Pause" : "Play"} onClick={() => void call("play", { on: !song.playing })}>
        {song.playing ? <Pause /> : <Play />}
      </IconButton>
      <button type="button" title="Open another song" onClick={openSong} className="max-w-44 min-w-0 truncate rounded hover:underline">
        {song.title}
      </button>
      <div className="flex w-40">
        <Slider
          label="Position in the song"
          min={0}
          max={Math.max(length, 1)}
          step={0.5}
          value={[at]}
          onValueChange={([v]) => {
            released.current = false;
            setTo(v);
          }}
          onValueCommit={([v]) => {
            released.current = true;
            void call("seek", { to: v });
          }}
        />
      </div>
      <span className="w-18 text-soft tabular-nums">
        {clock(at)} / {clock(length)}
      </span>
      <Volume2 className="size-4 shrink-0 text-soft" />
      <div className="flex w-16">
        <Slider
          label="Volume"
          min={0}
          max={1}
          step={0.01}
          value={[volume]}
          onValueChange={([v]) => {
            setVolume(v);
            void call("volume", { value: v });
          }}
        />
      </div>
      <IconButton label="Close the song and use the test beat" onClick={() => void call("close_song")}>
        <X />
      </IconButton>
    </div>
  );
}
