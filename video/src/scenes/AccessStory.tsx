import {AbsoluteFill} from 'remotion';
import {ramp, usePortrait} from '../design';
import {color, sheen} from '../theme';
import {Learner, SharedLearners} from './People';

const actions = ['Watch', 'Listen', 'Read', 'Save'];

export function Reality({frame}: {frame: number}) {
  const tall = usePortrait();
  const rise = ramp(frame, 82, 143);
  const glow = .78 + .22 * Math.cos(frame * Math.PI / 57);
  return <AbsoluteFill style={{alignItems: 'center', justifyContent: 'flex-end', textAlign: 'center', paddingBottom: tall ? 518 : 100, boxSizing: 'border-box'}}>
    <div style={{
      position: 'absolute', top: '44%', width: 137, height: 158, borderRadius: 11,
      transform: `translateY(${-73 * rise}px) scale(${1 - .49 * rise})`,
      opacity: ramp(frame, 0, 21) * (1 - ramp(frame, 65, 107)),
      background: color.blue, boxShadow: `0 0 ${53 * glow}px #4f8bffa6, 0 0 ${150 * glow}px #4f8bff65, inset 0 1px #edf2fa9e`,
    }}/>
    <div style={{opacity: rise, transform: `translateY(${24 * (1 - rise)}px)`, fontSize: tall ? 93 : 99, lineHeight: 1.02, letterSpacing: '-.066em', fontWeight: 600, maxWidth: tall ? 898 : 1410}}>
      For many students,<br/>the internet is <span style={{color: color.blue}}>one bar.</span>
    </div>
  </AbsoluteFill>;
}

export function Locked({frame}: {frame: number}) {
  const tall = usePortrait();
  return <AbsoluteFill style={{
    display: 'grid', alignItems: 'center', alignContent: 'center',
    gridTemplateColumns: tall ? '1fr' : 'minmax(0, 1fr) minmax(0, 1fr)',
    padding: tall ? '100px 81px' : '78px 130px', boxSizing: 'border-box', gap: tall ? 22 : 45,
  }}>
    <div style={{order: tall ? 2 : 0, fontSize: tall ? 97 : 94, lineHeight: 1.04, fontWeight: 600, letterSpacing: '-.064em'}}>
      {['Video lessons stall.', 'Data runs out.', 'Learning stops.'].map((line, i) => {
        const show = ramp(frame, 14 + i * 59, 43 + i * 59);
        return <div key={line} style={{opacity: show, transform: `translateY(${18 * (1 - show)}px)`, color: i < 2 ? color.muted : color.text, marginTop: i === 2 ? 19 : undefined}}>{line}</div>;
      })}
    </div>
    <div style={{transform: `translateY(${28 * (1 - ramp(frame, 0, 44))}px)`}}><Learner frame={frame}/></div>
  </AbsoluteFill>;
}

export function Access({frame}: {frame: number}) {
  const tall = usePortrait();
  const show = ramp(frame, 85, 159);
  const unlock = ramp(frame, 143, 241);
  const watch = ramp(frame, 213, 278);
  const width = tall ? 815 : 870;
  const cardHeight = tall ? 463 : 430;
  return <AbsoluteFill style={{
    alignItems: 'center', justifyContent: 'center', textAlign: 'center',
    opacity: show, transform: `translateY(${36 * (1 - show)}px)`,
  }}>
    <div style={{position: 'relative', width, height: cardHeight, marginTop: tall ? -90 : -12}}>
      {[3, 2, 1].map((i) => <div key={i} style={{
        position: 'absolute', inset: 0, border: '1px solid #456894', borderRadius: 38, background: color.card,
        transform: `translateY(${i * 20 * (1 - unlock)}px) scale(${1 - i * .028 * (1 - unlock)} )`, opacity: 1 - unlock,
      }}/>)}
      <div style={{
        position: 'absolute', inset: 0, borderRadius: 38, border: `1px solid ${unlock > .5 ? '#698dc5' : color.edge}`,
        background: sheen, overflow: 'hidden', boxShadow: `0 26px 95px #0009, 0 0 ${96 * unlock}px #4f8bff36`,
      }}>
        <svg viewBox="0 0 860 420" preserveAspectRatio="none" width="100%" height="100%" aria-hidden="true" style={{display: 'block'}}>
          <defs>
            <pattern id="lesson-grid" width="32" height="32" patternUnits="userSpaceOnUse"><path d="M32 0H0v32" fill="none" stroke="#94baf3" opacity=".16"/></pattern>
            <linearGradient id="lesson-sheen" x2="1" y2="1"><stop stopColor="#3b6596"/><stop offset="1" stopColor="#1b304e"/></linearGradient>
          </defs>
          <g opacity={watch}>
            <rect width="860" height="420" fill="url(#lesson-sheen)"/>
            <rect width="860" height="420" fill="url(#lesson-grid)"/>
            <g transform={`translate(430 210) scale(${.89 + watch * .11})`}>
              <path d="M-133 105v-198L161 105Z" fill="#70a6f836" stroke="#d2e6ff" strokeWidth="4.5" strokeLinejoin="round"/>
              <path d="M-133 66h39v39M-133-93l-25 0m25 198v26m294-26v26" fill="none" stroke="#c2d9ff" strokeWidth="2.8"/>
              <path d="M-111-86L155 94M-127 113h281" fill="none" stroke="#6f9ad4" strokeWidth="1.5" strokeDasharray="4 5"/>
              <circle cx="-133" cy="-93" r="6" fill={color.text}/><circle cx="161" cy="105" r="6" fill={color.text}/>
              <circle cx="-133" cy="105" r="6" fill={color.text}/>
            </g>
          </g>
          <g opacity={1 - watch}>
            <circle cx="430" cy="210" r="39" fill="none" stroke={color.edge} strokeWidth="5"/>
            <circle cx="430" cy="210" r="39" fill="none" stroke={color.blue} strokeWidth="5" strokeLinecap="round" strokeDasharray="69 250" transform={`rotate(${frame * 3} 430 210)`}/>
          </g>
        </svg>
      </div>
    </div>
    <div style={{display: 'flex', justifyContent: 'center', alignItems: 'center', gap: tall ? 29 : 33, marginTop: 28, opacity: ramp(frame, 253, 300)}}>
      {actions.map((action, i) => <span key={action} style={{fontSize: tall ? 32 : 34, color: i === 0 ? color.text : color.muted}}>
        {i > 0 && <span style={{color: color.blue, marginRight: tall ? 25 : 30}}>·</span>}{action}
      </span>)}
    </div>
    <div style={{maxWidth: tall ? 890 : 1260, fontSize: tall ? 76 : 77, lineHeight: 1.05, letterSpacing: '-.058em', fontWeight: 600, marginTop: tall ? 53 : 43}}>
      onebar makes heavy video<br/>easier to open and save.
    </div>
  </AbsoluteFill>;
}

export function Offline({frame}: {frame: number}) {
  const tall = usePortrait();
  const shared = ramp(frame, 59, 138);
  const off = ramp(frame, 0, 30);
  return <AbsoluteFill style={{alignItems: 'center', justifyContent: 'center', textAlign: 'center', paddingTop: tall ? 268 : 175, boxSizing: 'border-box'}}>
    <div style={{width: 33, height: 42, borderRadius: 4, marginBottom: 20, background: off > .65 ? color.edge : color.blue, opacity: .82 - .43 * off}}/>
    <div style={{fontSize: tall ? 85 : 90, lineHeight: 1.03, letterSpacing: '-.066em', fontWeight: 600}}>
      No signal. Still works.
    </div>
    <div style={{width: tall ? 894 : 1040, opacity: shared, transform: `translateY(${19 * (1 - shared)}px)`}}>
      <SharedLearners frame={frame}/>
    </div>
    <div style={{opacity: shared, fontWeight: 500, letterSpacing: '-.045em', color: color.muted, fontSize: 42, lineHeight: 1.22}}>
      Save it once. Share it offline.<br/>Keep learning together.
    </div>
  </AbsoluteFill>;
}
