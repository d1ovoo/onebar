import {AbsoluteFill, Audio, staticFile, useCurrentFrame} from 'remotion';
import {ramp} from './design';
import {Access, Locked, Offline, Reality} from './scenes/AccessStory';
import {Closing} from './scenes/Closing';
import {World} from './scenes/World';
import {color, space} from './theme';

const scenes = [
  {start: 0, end: 360, Scene: Reality},
  {start: 360, end: 810, Scene: Locked},
  {start: 810, end: 1350, Scene: Access},
  {start: 1350, end: 1770, Scene: Offline},
  {start: 1770, end: 2100, Scene: Closing},
];

export function Showcase() {
  const f = useCurrentFrame();
  return <AbsoluteFill style={{backgroundColor: color.bg, color: color.text, fontFamily: space, overflow: 'hidden'}}>
    <AbsoluteFill style={{background: `radial-gradient(ellipse at 50% 43%, ${color.card}, ${color.bg} 72%)`}}/>
    {f < 1790 && <World frame={f}/>}
    {scenes.map(({start, end, Scene}) => {
      if (f < start || f >= end + 30) return null;
      const opacity = (start === 0 ? 1 : ramp(f, start, start + 30)) *
        (end === 2100 ? 1 : 1 - ramp(f, end, end + 30));
      return <AbsoluteFill key={start} style={{opacity}}><Scene frame={f - start}/></AbsoluteFill>;
    })}
    <Audio src={staticFile('audio-bed.mp3')}/>
  </AbsoluteFill>;
}
