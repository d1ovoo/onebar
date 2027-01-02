import type {CSSProperties, ReactNode} from 'react';
import {AbsoluteFill, interpolate, spring, useCurrentFrame, useVideoConfig} from 'remotion';
import {color, emblem, mono, sheen} from './theme';

export const usePortrait = () => useVideoConfig().height > useVideoConfig().width;
export const between = (f: number, from: number, to: number, a = 0, b = 1) =>
  interpolate(f, [from, to], [a, b], {extrapolateLeft: 'clamp', extrapolateRight: 'clamp'});

export const settle = (f: number, delay = 0) => spring({
  frame: f - delay, fps: 60, config: {mass: 0.9, damping: 21, stiffness: 126},
});

export function Rise({children, delay = 0, style}: {children: ReactNode; delay?: number; style?: CSSProperties}) {
  const f = useCurrentFrame();
  const s = settle(f, delay);
  return <div style={{opacity: between(f, delay, delay + 20), transform: `translateY(${31 * (1 - s)}px)`, ...style}}>{children}</div>;
}

export function Emblem({size = 44, glow = false}: {size?: number; glow?: boolean}) {
  return <svg viewBox={emblem.viewBox} width={size} height={size * 23 / 25} aria-hidden="true" style={{overflow: 'visible', display: 'block'}}>
    <path fill={color.blue} d={emblem.active} style={glow ? {filter: 'drop-shadow(0 0 1px #4F8BFF) drop-shadow(0 0 2px #4F8BFF)'} : undefined}/>
    <path fill={color.text} opacity=".35" d={emblem.inactive}/>
  </svg>;
}

export function Label({children, style}: {children: ReactNode; style?: CSSProperties}) {
  return <div style={{fontFamily: mono, fontWeight: 600, fontSize: 21, lineHeight: 1.25, letterSpacing: '0.125em', textTransform: 'uppercase', color: color.muted, ...style}}>{children}</div>;
}

export function Title({children, size, style}: {children: ReactNode; size?: number; style?: CSSProperties}) {
  const vertical = usePortrait();
  return <div style={{fontSize: size ?? (vertical ? 96 : 106), fontWeight: 700, lineHeight: 0.99, letterSpacing: '-0.072em', ...style}}>{children}</div>;
}

export function Copy({children, style}: {children: ReactNode; style?: CSSProperties}) {
  return <div style={{fontSize: 34, color: color.muted, lineHeight: 1.32, letterSpacing: '-.025em', ...style}}>{children}</div>;
}

export function Panel({children, style}: {children: ReactNode; style?: CSSProperties}) {
  return <div style={{background: sheen, border: `1px solid ${color.edge}`, borderRadius: 30, boxShadow: '0 22px 65px #0005, inset 0 1px #d3e8ff16', ...style}}>{children}</div>;
}

export function Stage({children, style}: {children: ReactNode; style?: CSSProperties}) {
  const vertical = usePortrait();
  return <AbsoluteFill style={{inset: vertical ? '176px 82px 162px' : '135px 126px 131px', width: 'auto', height: 'auto', ...style}}>{children}</AbsoluteFill>;
}

export type IconName = 'video' | 'slides' | 'voice' | 'text' | 'sd' | 'usb' | 'share' | 'box' | 'check' | 'download';
const paths: Record<IconName, string> = {
  video: 'M4 5h16v14H4z M10 9l5 3-5 3z',
  slides: 'M6 7h14v12H6z M3 15V4h14 M8 16l3-4 2 2 3-4 2 3',
  voice: 'M3 10v4 M7.5 7v10 M12 3v18 M16.5 7v10 M21 10v4',
  text: 'M6 3h8l4 4v14H6z M14 3v5h4 M9 12h6 M9 16h6',
  sd: 'M8 3h9l3 3v15H4V8z M9 7v4 M12 6v5 M15 6v5 M17.5 7v4',
  usb: 'M7 8h10v13H7z M9 8V3h6v5 M11 5v1 M13 5v1 M10 15h4',
  share: 'M12 3v18l5-5-8-8 M12 3l5 5-8 8 M4 9l2 3-2 3 M20 9l2 3-2 3',
  box: 'M3 7l9-4 9 4v10l-9 4-9-4z M3 7l9 4 9-4 M12 11v10 M8 5l8 4',
  check: 'M5 12l4 4 10-10',
  download: 'M12 3v12 M7 10l5 5 5-5 M4 15v5h16v-5',
};

export function Icon({name, size = 38}: {name: IconName; size?: number}) {
  return <svg width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true" style={{display: 'block'}}>
    <path d={paths[name]} stroke={color.blue} strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round"/>
  </svg>;
}
