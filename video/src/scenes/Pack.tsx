import {useCurrentFrame} from 'remotion';
import {between, Copy, Icon, type IconName, Label, Panel, Rise, Stage, Title, usePortrait} from '../design';
import {color, mono} from '../theme';

const destinations: {name: string; note: string; icon: IconName}[] = [
  {name: 'SD cards', note: 'Pass around', icon: 'sd'},
  {name: 'USB sticks', note: 'Plug in', icon: 'usb'},
  {name: 'Bluetooth / Quick Share', note: 'Send nearby', icon: 'share'},
  {name: 'Kiwix classroom boxes', note: '.zim archive', icon: 'box'},
];

export function Pack() {
  const f = useCurrentFrame();
  const vertical = usePortrait();
  const command = 'onebar pack';
  const routes = vertical
    ? ['M35 0V21H223V39', 'M35 0V21H693V39', 'M35 0V21H458V261H223V274', 'M35 0V21H458V261H693V274']
    : [201, 623, 1045, 1467].map((x) => `M35 0V19H${x}V39`);
  return <Stage style={{justifyContent: 'center'}}>
    <Rise delay={5}><Label style={{marginBottom: 22}}>05 &nbsp;/&nbsp; Offline distribution</Label></Rise>
    <Rise delay={12}><Title size={vertical ? 105 : 111}>Pack it. Pass it on.</Title></Rise>
    <Rise delay={17}><Copy style={{marginTop: 23}}>Get lessons into classrooms without constant internet.</Copy></Rise>
    <Rise delay={35} style={{marginTop: vertical ? 66 : 45}}>
      <Panel style={{display: 'flex', alignItems: 'center', justifyContent: 'space-between', maxWidth: vertical ? '100%' : 680, padding: vertical ? '28px 32px' : '21px 30px', background: '#111a2c', borderRadius: 19}}>
        <div style={{fontSize: 37, fontFamily: mono, minHeight: 49}}>
          <span style={{color: color.blue}}>$ </span>{command.slice(0, Math.max(0, Math.floor((f - 41) / 3) + 1))}
          <span style={{color: color.blue}}>{f < 75 ? '▍' : ''}</span>
        </div>
        <Label style={{fontSize: 16}}>Offline export</Label>
      </Panel>
    </Rise>
    <div style={{position: 'relative', paddingTop: 39}}>
      <svg aria-hidden="true" width="100%" height={vertical ? 274 : 39} viewBox={vertical ? '0 0 916 274' : '0 0 1668 39'} style={{position: 'absolute', top: 0}}>
        {routes.map((d, i) => <path key={d} d={d} fill="none" stroke={color.blue} strokeWidth="2" opacity=".74" pathLength={1}
          strokeDasharray={1} strokeDashoffset={1 - between(f, 62 + i * 7, 84 + i * 12)}/>)}
      </svg>
      <div style={{display: 'grid', gridTemplateColumns: vertical ? 'repeat(2, 1fr)' : 'repeat(4, 1fr)', gap: vertical ? 24 : 20}}>
        {destinations.map(({name, icon, note}, i) => <Rise key={name} delay={70 + i * 12}>
          <Panel style={{padding: vertical ? '28px 32px' : '24px 25px', height: vertical ? 211 : 192, display: 'flex', flexDirection: 'column', justifyContent: 'space-between'}}>
            <Icon name={icon} size={43}/>
            <div>
              <div style={{fontSize: vertical ? 38 : 36, lineHeight: 1.06, letterSpacing: '-.057em', fontWeight: 700, maxWidth: 330}}>{name}</div>
              <Label style={{fontSize: 16, marginTop: 9}}>{note}</Label>
            </div>
          </Panel>
        </Rise>)}
      </div>
    </div>
  </Stage>;
}
