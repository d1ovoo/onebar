import type {ComponentType} from 'react';
import {AbsoluteFill, Audio, Sequence, staticFile, useCurrentFrame} from 'remotion';
import {between, Emblem, Label, usePortrait} from './design';
import {color, mono, space} from './theme';
import {Hook} from './scenes/Hook';
import {Compress} from './scenes/Compress';
import {Modes} from './scenes/Modes';
import {Demo} from './scenes/Demo';
import {Pack} from './scenes/Pack';
import {Trust} from './scenes/Trust';
import {Finale} from './scenes/Finale';

const marks = [0, 240, 540, 900, 1260, 1560, 1800, 2100];
const beats: {scene: ComponentType; name: string}[] = [
  {scene: Hook, name: 'The problem'}, {scene: Compress, name: 'Compression'}, {scene: Modes, name: 'Study modes'},
  {scene: Demo, name: 'Live demo'}, {scene: Pack, name: 'Distribution'}, {scene: Trust, name: 'Open by design'},
  {scene: Finale, name: 'Onebar'},
];

export function Showcase() {
  const f = useCurrentFrame();
  const vertical = usePortrait();
  const current = beats.findLastIndex((_, i) => f >= marks[i]);
  const margin = vertical ? 82 : 126;
  const shine = between(f, 0, 2099, 10, 88);
  return <AbsoluteFill style={{backgroundColor: color.bg, color: color.text, fontFamily: space, overflow: 'hidden'}}>
    <AbsoluteFill style={{
      backgroundImage: `radial-gradient(ellipse at ${shine}% 30%, #365d9840, transparent 63%), linear-gradient(#6b9bef12 1px, transparent 1px), linear-gradient(90deg, #6b9bef12 1px, transparent 1px)`,
      backgroundSize: 'auto, 80px 80px, 80px 80px',
      maskImage: 'linear-gradient(#000, #000 50%, #0005)',
    }}/>
    {beats.map(({scene: Scene}, i) => {
      const end = marks[i + 1];
      const into = i === 0 ? 1 : between(f, marks[i], marks[i] + 14);
      const out = i === beats.length - 1 ? 1 : between(f, end, end + 14, 1, 0);
      return <Sequence key={marks[i]} from={marks[i]} durationInFrames={end - marks[i] + (i < beats.length - 1 ? 14 : 0)}>
        <AbsoluteFill style={{opacity: into * out}}><Scene/></AbsoluteFill>
      </Sequence>;
    })}
    <div style={{position: 'absolute', top: vertical ? 82 : 57, left: margin, right: margin, display: 'flex', justifyContent: 'space-between', alignItems: 'center'}}>
      <div style={{display: 'flex', alignItems: 'center', gap: 14, fontSize: 34, fontWeight: 700, letterSpacing: '-.064em'}}>
        <Emblem size={37}/> onebar
      </div>
      <Label style={{fontSize: 18, color: color.steel}}>Field notes <span style={{color: color.blue}}> / </span> 01</Label>
    </div>
    <div style={{position: 'absolute', bottom: vertical ? 75 : 51, left: margin, right: margin, fontFamily: mono, fontSize: 18, color: color.muted}}>
      <div style={{display: 'flex', gap: 6, marginBottom: 17}}>
        {beats.map((beat, i) => <div key={beat.name} style={{height: 2, flex: marks[i + 1] - marks[i], background: color.edge}}>
          <div style={{background: color.blue, height: 2, width: `${between(f, marks[i], marks[i + 1] - 1) * 100}%`}}/>
        </div>)}
      </div>
      <div style={{display: 'flex', justifyContent: 'space-between', letterSpacing: '0.08em', textTransform: 'uppercase'}}>
        <span>{String(current + 1).padStart(2, '0')} / {beats[current].name}</span>
        <span>Built for low data</span>
      </div>
    </div>
    <Audio src={staticFile('audio-bed.mp3')}/>
  </AbsoluteFill>;
}
