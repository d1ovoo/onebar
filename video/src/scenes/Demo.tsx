import {Freeze, OffthreadVideo, staticFile, useCurrentFrame} from 'remotion';
import {between, Copy, Label, Panel, Rise, Stage, Title, usePortrait} from '../design';
import {color, mono} from '../theme';

const actions = [
  {at: 0, name: 'See data size before you tap'},
  {at: 130, name: 'Switch study modes'},
  {at: 182, name: 'Save the lesson to your phone'},
  {at: 242, name: 'Play and take a quiz offline'},
];

export function Demo() {
  const f = useCurrentFrame();
  const vertical = usePortrait();
  const active = actions.findLastIndex(({at}) => f >= at);
  const width = vertical ? 412 : 326;
  return <Stage style={{
    display: 'grid', gridTemplateColumns: vertical ? '1fr' : '1fr 720px', alignItems: 'center', alignContent: 'center',
    columnGap: 92, rowGap: 33,
  }}>
    <div style={{gridColumn: 1, gridRow: 1, alignSelf: vertical ? 'auto' : 'center'}}>
      <Rise delay={5}><Label style={{marginBottom: 19}}>04 &nbsp;/&nbsp; Real student portal</Label></Rise>
      <Rise delay={10}><Title size={vertical ? 89 : 104}>Try a lesson.</Title></Rise>
      <Rise delay={18}><Copy style={{marginTop: 24, maxWidth: 640}}>The live demo, from choosing a lesson to using it offline.</Copy></Rise>
    </div>
    <div style={{gridColumn: vertical ? 1 : 2, gridRow: vertical ? 2 : '1 / 3', justifySelf: 'center', position: 'relative'}}>
      <Panel style={{padding: vertical ? 15 : 13, borderRadius: 47, borderColor: '#7590B8', transform: `translateX(${between(f, 0, 28, 21, 0)}px)`, boxShadow: '0 0 100px #4f8bff26, 0 26px 80px #0009, inset 0 0 0 3px #d4e9ff1f'}}>
        <div style={{width, height: width * 1012 / 468, background: '#edf2fa', borderRadius: 33, overflow: 'hidden', position: 'relative'}}>
          <Freeze frame={359} active={f > 359}>
            <OffthreadVideo src={staticFile('demo-capture.mp4')} muted style={{width: '100%', height: '100%', display: 'block'}}/>
          </Freeze>
        </div>
      </Panel>
      {!vertical && <Label style={{position: 'absolute', top: '50%', left: 'calc(100% + 40px)', writingMode: 'vertical-rl', fontSize: 17, whiteSpace: 'nowrap', transform: 'translateY(-50%)'}}>Live capture / Maths, Year 9</Label>}
    </div>
    <div style={{
      gridColumn: 1, gridRow: vertical ? 3 : 2, display: 'grid',
      gridTemplateColumns: vertical ? '1fr 1fr' : '1fr', gap: vertical ? 13 : 12,
    }}>
      {actions.map(({name}, i) => <div key={name} style={{
        minHeight: 65, border: `1px solid ${i === active ? color.blue : color.edge}`, borderRadius: 14,
        background: i === active ? '#213957' : '#1721369e', display: 'flex', alignItems: 'center',
        gap: vertical ? 13 : 17, padding: vertical ? '9px 13px' : '12px 18px',
        color: i === active ? color.text : color.muted, fontSize: vertical ? 25 : 30, fontWeight: 600,
      }}>
        <span style={{fontFamily: mono, fontSize: 17, color: color.blue}}>0{i + 1}</span>{name}
      </div>)}
    </div>
  </Stage>;
}
