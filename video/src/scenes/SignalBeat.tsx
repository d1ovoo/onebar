import {AbsoluteFill} from 'remotion';
import {ramp, usePortrait} from '../design';
import {color} from '../theme';

export function SignalBeat({frame, offline = false}: {frame: number; offline?: boolean}) {
  const tall = usePortrait();
  const text = offline ? ramp(frame, 4, 15) : ramp(frame, 65, 103);
  const light = offline ? 1 - ramp(frame, 1, 16) : ramp(frame, 0, 35);
  const pulse = .82 + .18 * Math.cos((frame - 32) * Math.PI / 54);
  const barSize = (offline ? 80 : tall ? 177 : 208) * (1 - .24 * text);
  return <AbsoluteFill style={{alignItems: 'center', justifyContent: 'center', textAlign: 'center', background: `radial-gradient(ellipse at 50% 45%, #182947, ${color.bg} 62%)`}}>
    <div style={{
      position: 'absolute', top: tall ? '44%' : '41%', left: '50%',
      width: barSize * .83, height: barSize, borderRadius: barSize * .09,
      background: offline ? color.edge : color.blue, opacity: offline ? .32 + .68 * light : light,
      transform: `translate(-50%, ${-50 - 86 * text}%)`,
      boxShadow: `0 0 ${42 * pulse}px #4f8bffa8, 0 0 ${140 * pulse}px #4f8bff48, inset 0 1px #d1e3ffb0`,
      filter: offline ? `brightness(${.30 + .70 * light})` : undefined,
    }}/>
    <div style={{
      maxWidth: offline ? (tall ? 850 : 1500) : (tall ? 872 : 1380),
      marginTop: tall ? 76 : 122, opacity: text, transform: `translateY(${24 * (1 - text)}px)`,
      fontSize: offline ? (tall ? 120 : 139) : tall ? 115 : 125, fontWeight: 600, letterSpacing: '-.066em', lineHeight: 1,
    }}>
      {offline ? 'No signal. Still works.' : "School lessons shouldn't need fast internet."}
    </div>
  </AbsoluteFill>;
}
