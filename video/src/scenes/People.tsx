import {ramp} from '../design';
import {color} from '../theme';

const people = [
  {skin: '#a66b56', light: '#db9a78', hair: '#142030', coat: '#32578a', seam: '#527baa', style: 'curl'},
  {skin: '#6e4641', light: '#b57861', hair: '#0f1928', coat: '#345978', seam: '#5d83a7', style: 'braid'},
  {skin: '#aa7159', light: '#efb595', hair: '#23304a', coat: '#446792', seam: '#6890bc', style: 'straight'},
];

function Person({kind, x, y, scale = 1, stalled = false}: {kind: number; x: number; y: number; scale?: number; stalled?: boolean}) {
  const {skin, light, hair, coat, seam, style} = people[kind];
  return <g transform={`translate(${x} ${y}) scale(${scale})`}>
    <ellipse cx="98" cy="211" rx="86" ry="11" fill="#08101c" opacity=".6"/>
    {style === 'braid' && <path d="M52 58q-23 30-17 72 5 31-10 48 37 1 38-42l9-81z" fill={hair}/>}
    <path d="M12 202q4-55 35-68l32-10 41-1 27 11q31 13 39 68l-45 10-48-6-45 6z" fill={coat}/>
    <path d="M39 179l-5 27m123-29 9 28M70 130l10 31 21-12 18 11 12-30" fill="none" stroke={seam} strokeWidth="2.5"/>
    <path d="M79 101h39l1 27-21 22-22-21z" fill={skin}/>
    <path d="M54 56q-2-49 45-49 44 0 48 49l-7 37-83-7z" fill={hair}/>
    {style === 'curl' && <path d="M55 57q-12-16-4-27-7-16 12-24 4-14 21-11 9-11 24-4 16-3 21 8 17 1 21 15 8 5 4 19 6 9-7 20l-13-16-61 4z" fill={hair}/>}
    <path d="M61 63q-12-8-11 7 2 15 14 15m72-22q12-8 11 7-2 15-14 15" fill={skin}/>
    <path d="M63 49q15-6 25-21 20 15 46 13l2 32q-2 31-23 43-14 9-29-1-22-10-24-39z" fill={light}/>
    <path d="M62 73q9 30 32 39 12 5 23 2-12 17-30 6Q63 109 60 80z" fill={skin} opacity=".7"/>
    {style === 'straight' && <path d="M61 61q-3-30 10-39 22-17 53-3 19 8 18 43l-12-20q-19 6-38-10-11 17-29 20z" fill={hair}/>}
    <path d={stalled ? 'M78 68l11 2m20 0 12-3m-20 8-3 10 5 1m-13 13q10-3 20 0' : 'M78 69q6-4 11 1m20 0q6-5 12-1m-20 6-3 10 5 1m-13 12q10 7 20 0'}
      fill="none" stroke="#342832" strokeLinecap="round" strokeWidth="2"/>
    <path d="M66 168l66 1-10 40-47 1z" fill="#9fbded" stroke="#192d4d" strokeWidth="4"/>
    <path d="M95 184l10 5-10 5z" fill="#253f67"/>
    <path d="M60 194q5-9 16-5l5 13-21 2zm64 8 6-13q9-2 17 5l-1 10z" fill={light}/>
  </g>;
}

export function Learner({frame}: {frame: number}) {
  return <svg viewBox="0 0 650 490" width="100%" aria-hidden="true" style={{display: 'block', overflow: 'visible'}}>
    <defs>
      <radialGradient id="student-light"><stop stopColor="#365c95"/><stop offset="1" stopColor="#172136" stopOpacity="0"/></radialGradient>
    </defs>
    <ellipse cx="310" cy="253" rx="265" ry="217" fill="url(#student-light)" opacity=".61"/>
    <circle cx="309" cy="238" r="181" fill="none" stroke="#7593bd" strokeWidth="1" opacity=".24"/>
    <circle cx="309" cy="238" r="218" fill="none" stroke="#7593bd" strokeWidth="1" opacity=".13"/>
    <path d="M45 450h540m-515 19h492M421 119l86-53v151H421zm0 0h86m-42-26v120" fill="none" stroke="#7d9bc4" opacity=".26" strokeWidth="2"/>
    <Person kind={0} x={113} y={102} scale={1.57} stalled/>
    <g transform="translate(386 283)">
      <rect width="201" height="113" rx="12" fill="#142137" stroke="#6989b6" strokeWidth="2"/>
      <path d="M6 92h188M15 102h35" stroke="#6081aa" opacity=".5"/>
      <circle cx="101" cy="47" r="18" fill="none" stroke="#597394" strokeWidth="3"/>
      <circle cx="101" cy="47" r="18" fill="none" stroke={color.blue} strokeWidth="3" strokeDasharray="32 100"
        strokeLinecap="round" transform={`rotate(${frame * 4} 101 47)`}/>
    </g>
  </svg>;
}

export function SharedLearners({frame}: {frame: number}) {
  return <svg viewBox="0 0 880 310" width="100%" aria-hidden="true" style={{display: 'block', overflow: 'visible'}}>
    {[0, 1, 2].map((kind) => {
      const x = 152 + kind * 288;
      const on = ramp(frame, kind * 48 + 22, kind * 48 + 82);
      return <g key={kind}>
        {kind > 0 && <path d={`M${x - 288},110 Q${x - 144},-6 ${x},110`} fill="none" stroke={color.blue} strokeWidth="3" pathLength="1"
          strokeDasharray="1" strokeDashoffset={1 - on} opacity={on * .86}/>}
        <circle cx={x} cy="154" r="109" fill="#14243d" stroke="#5376aa" strokeWidth="1.4"/>
        <circle cx={x} cy="154" r={111 + on * 16} fill="none" stroke={color.blue} opacity={on * .42}/>
        <Person kind={kind} x={x - 87} y={57} scale={.88}/>
        <circle cx={x} cy="268" r="6" fill="#daebff" stroke={color.blue} strokeWidth="3" opacity={.35 + on * .65}/>
      </g>;
    })}
  </svg>;
}
