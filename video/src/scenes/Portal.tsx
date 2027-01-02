import {AbsoluteFill, Freeze, OffthreadVideo, Sequence, staticFile} from 'remotion';
import {ramp, usePortrait} from '../design';
import {color, sheen} from '../theme';

export function Portal({frame}: {frame: number}) {
  const tall = usePortrait();
  const width = tall ? 626 : 367;
  const intro = ramp(frame, 0, 38);
  const pick = ramp(frame, 76, 145);
  const save = ramp(frame, 520, 650);
  const offline = ramp(frame, 974, 1020);
  const quiz = ramp(frame, 1121, 1143);
  const scale = (.84 + .16 * intro) + (tall ? .33 : .70) * pick + (tall ? .18 : .53) * save - (tall ? .21 : .35) * offline + (tall ? .05 : .17) * quiz;
  const x = tall ? 0 : (1 - pick) * 301;
  const y = (tall ? 140 : 155) * pick * (1 - save) + (tall ? 39 : 68) * offline - (tall ? 22 : 13) * quiz;
  const tilt = (tall ? 5 : 8) * (1 - pick) * intro;
  const caption = intro * (1 - ramp(frame, 82, 119));
  return <AbsoluteFill>
    <div style={{
      position: 'absolute', left: '50%', top: '50%',
      width: width + 24, height: width * 844 / 390 + 24, padding: 12, boxSizing: 'border-box',
      transform: `translate(-50%, -50%) translate(${x}px, ${y}px) perspective(1800px) rotateY(${-tilt}deg) scale(${scale})`,
      borderRadius: 43, border: `1px solid ${color.edge}`, background: sheen,
      boxShadow: '0 40px 120px #000a, 0 0 85px #4f8bff20, inset 0 0 0 2px #e8f2ff23',
    }}>
      <div style={{position: 'relative', height: '100%', width: '100%', overflow: 'hidden', borderRadius: 32, background: color.card}}>
        <Sequence durationInFrames={930}>
          <OffthreadVideo src={staticFile('demo-capture.mp4')} muted style={{width: '100%', height: '100%'}}/>
        </Sequence>
        <Sequence from={930} durationInFrames={60}>
          <Freeze frame={929}>
            <OffthreadVideo src={staticFile('demo-capture.mp4')} muted style={{width: '100%', height: '100%'}}/>
          </Freeze>
        </Sequence>
        <Sequence from={990} durationInFrames={510}>
          <OffthreadVideo src={staticFile('demo-capture.mp4')} trimBefore={930} muted style={{width: '100%', height: '100%'}}/>
        </Sequence>
        <Sequence from={1500} durationInFrames={27}>
          <Freeze frame={1439}>
            <OffthreadVideo src={staticFile('demo-capture.mp4')} muted style={{width: '100%', height: '100%'}}/>
          </Freeze>
        </Sequence>
      </div>
    </div>
    <div style={{
      position: 'absolute', left: tall ? 0 : 170, right: tall ? 0 : undefined, top: tall ? 112 : '47%',
      textAlign: tall ? 'center' : 'left', color: color.muted, opacity: caption, fontSize: tall ? 37 : 43, letterSpacing: '-.038em',
    }}>Find a lesson.</div>
  </AbsoluteFill>;
}
