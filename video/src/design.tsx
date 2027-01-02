import {Easing, interpolate, useVideoConfig} from 'remotion';
import {color, emblem} from './theme';

export const usePortrait = () => useVideoConfig().height > useVideoConfig().width;
export const ramp = (frame: number, start: number, end: number, from = 0, to = 1) =>
  interpolate(frame, [start, end], [from, to], {
    extrapolateLeft: 'clamp', extrapolateRight: 'clamp', easing: Easing.inOut(Easing.cubic),
  });

export function Signal({size}: {size: number}) {
  return <svg viewBox={emblem.viewBox} width={size} height={size * 23 / 25} aria-hidden="true" style={{overflow: 'visible'}}>
    <path fill={color.blue} d={emblem.active} style={{filter: 'drop-shadow(0 0 1px #4F8BFF)'}}/>
    <path fill={color.text} opacity=".35" d={emblem.inactive}/>
  </svg>;
}
