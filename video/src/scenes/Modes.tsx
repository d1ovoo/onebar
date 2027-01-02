import {useCurrentFrame} from 'remotion';
import {between, Icon, type IconName, Label, Panel, Rise, Stage, Title, usePortrait} from '../design';
import {color} from '../theme';

const modes: {name: string; icon: IconName; detail: string}[] = [
  {name: 'Video', icon: 'video', detail: '8.6 MB'},
  {name: 'Slides + Voice', icon: 'slides', detail: 'Still slides + narration'},
  {name: 'Voice only', icon: 'voice', detail: 'Just the audio'},
  {name: 'Text transcript', icon: 'text', detail: '0.06 MB'},
];

const wideRoutes = [
  'M348 149H467Q489 149 489 127V69Q489 56 502 56H568',
  'M348 162H467Q489 162 489 140V22Q489 12 501 12H1060Q1076 12 1076 27V56H1118',
  'M348 186H467Q489 186 489 211V268Q489 280 502 280H568',
  'M348 199H459Q489 199 489 225V313Q489 330 505 330H1060Q1076 330 1076 313V280H1118',
];
const tallRoutes = [
  'M458 137V169H218V216',
  'M458 137V169H698V216',
  'M458 137V421H218V454',
  'M458 137V421H698V454',
];

export function Modes() {
  const f = useCurrentFrame();
  const vertical = usePortrait();
  const counted = between(f, 140, 187, 0, 5.7).toFixed(1);
  return <Stage style={{justifyContent: 'center'}}>
    <Rise delay={6}><Label style={{marginBottom: 18}}>03 &nbsp;/&nbsp; The mechanism</Label></Rise>
    <Rise delay={12}><Title size={vertical ? 108 : 101}>One lesson.<br style={{display: vertical ? 'block' : 'none'}}/>{' '}Four ways to study.</Title></Rise>
    <div style={{height: vertical ? 630 : 370, position: 'relative', marginTop: vertical ? 54 : 47}}>
      <svg aria-hidden="true" viewBox={vertical ? '0 0 916 630' : '0 0 1668 370'} width="100%" height="100%" style={{position: 'absolute', overflow: 'visible'}}>
        {(vertical ? tallRoutes : wideRoutes).map((d, i) => <path key={d} d={d} pathLength={1} fill="none" stroke={color.blue} strokeWidth={3}
          opacity={between(f, 28 + i * 12, 49 + i * 12, 0, .7)} strokeDasharray={1} strokeDashoffset={1 - between(f, 28 + i * 12, 53 + i * 12)}/>)}
      </svg>
      <Rise delay={22} style={{position: 'absolute', left: vertical ? 253 : 0, top: vertical ? 0 : 102, width: vertical ? 410 : 348}}>
        <Panel style={{padding: vertical ? '27px 28px' : '31px 27px', display: 'flex', alignItems: 'center', gap: 20}}>
          <Icon name="video" size={51}/>
          <div><Label style={{fontSize: 16, color: color.blue}}>Input</Label><div style={{fontSize: 39, fontWeight: 700, letterSpacing: '-.05em'}}>One lesson</div></div>
        </Panel>
      </Rise>
      {modes.map(({name, icon, detail}, i) => <Rise key={name} delay={50 + i * 13} style={{
        position: 'absolute', width: vertical ? 436 : 500, left: vertical ? (i % 2) * 480 : 568 + (i % 2) * 550,
        top: vertical ? 216 + Math.floor(i / 2) * 238 : 42 + Math.floor(i / 2) * 179,
      }}>
        <Panel style={{display: 'flex', alignItems: 'center', gap: 24, padding: vertical ? '34px 23px' : '27px 28px', minHeight: vertical ? 150 : 126}}>
          <Icon name={icon} size={47}/>
          <div>
            <div style={{fontSize: vertical ? 37 : 42, fontWeight: 700, letterSpacing: '-.065em', lineHeight: 1.1}}>{name}</div>
            <div style={{fontSize: 25, color: i === 0 || i === 3 ? color.steel : color.muted, marginTop: 7}}>{detail}</div>
          </div>
        </Panel>
      </Rise>)}
    </div>
    <Rise delay={120}><Label style={{fontSize: 17}}>Video and transcript: totals for six benchmark lessons</Label></Rise>
    <Rise delay={140} style={{marginTop: vertical ? 80 : 37}}>
      <div style={{fontSize: vertical ? 57 : 62, fontWeight: 700, letterSpacing: '-.062em'}}><span style={{color: color.blue}}>{counted} KB</span> core app <span style={{color: color.blue}}>·</span> zero autoplay</div>
      <Label style={{fontSize: 16, marginTop: 4}}>Gzipped app size</Label>
    </Rise>
  </Stage>;
}
