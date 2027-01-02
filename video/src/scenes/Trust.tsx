import {useCurrentFrame} from 'remotion';
import {Emblem, Icon, Label, Panel, Rise, settle, Stage, Title, usePortrait} from '../design';
import {color} from '../theme';

const promises = ['Free.', 'Open source (MIT).', 'Not for profit.'];

export function Trust() {
  const vertical = usePortrait();
  const f = useCurrentFrame();
  const scale = .89 + .11 * settle(f, 4);
  return <Stage style={{justifyContent: 'center', alignItems: 'center'}}>
    <Panel style={{
      width: vertical ? '100%' : 1360, padding: vertical ? '64px 61px' : '51px 64px',
      borderRadius: 45, transform: `scale(${scale})`, background: 'linear-gradient(129deg, #30415b, #172136 46%, #172136 77%, #283951)',
    }}>
      <div style={{display: 'flex', alignItems: 'center', justifyContent: 'space-between', marginBottom: vertical ? 57 : 45}}>
        <Label style={{color: color.steel}}>06 &nbsp;/&nbsp; Open by design</Label><Emblem size={vertical ? 56 : 48}/>
      </div>
      <div style={{display: 'flex', flexDirection: 'column', gap: vertical ? 19 : 9}}>
        {promises.map((item, i) => <Rise delay={15 + i * 19} key={item}>
          <Title size={vertical ? 90 : 96} style={{color: i === 0 ? color.blue : color.text}}>{item}</Title>
        </Rise>)}
      </div>
      <Rise delay={78} style={{marginTop: vertical ? 60 : 40, paddingTop: 29, borderTop: '1px solid #aac6ee55'}}>
        <div style={{display: 'flex', gap: 23, alignItems: 'center', fontSize: vertical ? 39 : 36, fontWeight: 500, letterSpacing: '-.036em', lineHeight: 1.18}}>
          <span style={{flexShrink: 0}}><Icon name="check" size={40}/></span>
          <span>Every lesson credits its creator and licence.</span>
        </div>
      </Rise>
    </Panel>
  </Stage>;
}
