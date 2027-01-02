import {AbsoluteFill, Audio, Sequence, staticFile, useCurrentFrame} from 'remotion';
import {ramp} from './design';
import {Closing} from './scenes/Closing';
import {Portal} from './scenes/Portal';
import {SignalBeat} from './scenes/SignalBeat';
import {color, space} from './theme';

export function Showcase() {
  const f = useCurrentFrame();
  const enter = ramp(f, 258, 294);
  const blackout = ramp(f, 1194, 1208) * (1 - ramp(f, 1275, 1305));
  const close = ramp(f, 1770, 1797);
  return <AbsoluteFill style={{backgroundColor: color.bg, color: color.text, fontFamily: space, overflow: 'hidden'}}>
    <AbsoluteFill style={{background: `radial-gradient(ellipse at 50% 45%, ${color.card}, ${color.bg} 67%)`}}/>
    {f < 294 && <AbsoluteFill style={{opacity: 1 - enter}}><SignalBeat frame={f}/></AbsoluteFill>}
    <Sequence from={270} durationInFrames={1527}>
      <AbsoluteFill style={{opacity: enter * (1 - blackout) * (1 - close)}}><Portal frame={f - 270}/></AbsoluteFill>
    </Sequence>
    {blackout > 0 && <AbsoluteFill style={{opacity: blackout}}><SignalBeat frame={f - 1200} offline/></AbsoluteFill>}
    {f >= 1770 && <AbsoluteFill style={{opacity: close}}><Closing frame={f - 1770}/></AbsoluteFill>}
    <Audio src={staticFile('audio-bed.mp3')}/>
  </AbsoluteFill>;
}
