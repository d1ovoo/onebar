import {AbsoluteFill} from 'remotion';
import {ramp, Signal, usePortrait} from '../design';
import {color} from '../theme';

export function Closing({frame}: {frame: number}) {
  const tall = usePortrait();
  const settle = ramp(frame, 0, 45);
  return <AbsoluteFill style={{justifyContent: 'center', alignItems: 'center', textAlign: 'center', transform: `translateY(${19 * (1 - settle)}px)`}}>
    <div style={{display: 'flex', alignItems: 'center', gap: 26, marginBottom: tall ? 64 : 38}}>
      <Signal size={tall ? 78 : 68}/>
      <div style={{fontSize: tall ? 81 : 72, letterSpacing: '-.076em', fontWeight: 700}}>onebar</div>
    </div>
    <div style={{maxWidth: tall ? 854 : 1320, fontSize: 113, lineHeight: 1.01, letterSpacing: '-.068em', fontWeight: 600}}>
      School lessons that work on <span style={{color: color.blue, whiteSpace: 'nowrap'}}>one bar</span> of signal.
    </div>
    <div style={{marginTop: tall ? 67 : 47, fontSize: tall ? 34 : 31, color: color.muted}}>Free · Open source · Not for profit</div>
    <div style={{marginTop: tall ? 30 : 21, fontSize: tall ? 36 : 32, fontWeight: 600}}>d1ovoo.github.io/onebar</div>
  </AbsoluteFill>;
}
