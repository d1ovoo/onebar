import {Emblem, Label, Panel, Rise, Stage, Title, usePortrait} from '../design';
import {color, mono} from '../theme';

const metrics = [
  {value: '25×', detail: 'Smaller benchmark video'},
  {value: '~2.6 MB', detail: 'Per 10 min of benchmark video'},
  {value: '5.7 KB', detail: 'Gzipped core app'},
  {value: '100%', detail: 'Offline after saving · free'},
];

export function Finale() {
  const vertical = usePortrait();
  return <Stage style={{
    display: 'grid', gridTemplateColumns: vertical ? '1fr' : '1fr 790px', gap: vertical ? 70 : 82,
    alignItems: 'center', alignContent: 'center',
  }}>
    <div>
      <Rise delay={4}>
        <div style={{display: 'flex', alignItems: 'center', gap: 19, marginBottom: vertical ? 38 : 37}}>
          <Emblem size={67} glow/>
          <span style={{fontSize: 57, fontWeight: 700, letterSpacing: '-.075em'}}>onebar</span>
        </div>
      </Rise>
      <Rise delay={16}><Title size={vertical ? 113 : 106}>School lessons that work on <span style={{color: color.blue, whiteSpace: 'nowrap'}}>one bar</span> of signal.</Title></Rise>
      {!vertical && <Rise delay={63} style={{marginTop: 44}}><Address/></Rise>}
    </div>
    <div style={{borderLeft: vertical ? undefined : '1px solid #557095', borderTop: vertical ? '1px solid #557095' : undefined, paddingLeft: vertical ? 0 : 45, paddingTop: vertical ? 43 : 0}}>
      <Rise delay={23}><Label style={{marginBottom: 20}}>Onebar in numbers</Label></Rise>
      <div style={{display: 'grid', gridTemplateColumns: '1fr 1fr', gap: vertical ? 16 : 15}}>
        {metrics.map(({value, detail}, i) => <Rise delay={28 + i * 12} key={detail}>
          <Panel style={{height: vertical ? 180 : 177, padding: vertical ? '23px 26px' : '21px 23px', borderRadius: 20}}>
            <div style={{fontSize: vertical ? 74 : 70, lineHeight: 1, fontWeight: 700, color: color.blue, letterSpacing: '-.075em', whiteSpace: 'nowrap'}}>{value}</div>
            <div style={{fontSize: vertical ? 25 : 24, color: color.text, lineHeight: 1.1, letterSpacing: '-.032em', marginTop: 12, maxWidth: 300}}>{detail}</div>
          </Panel>
        </Rise>)}
      </div>
      {vertical && <Rise delay={70} style={{marginTop: 43}}><Address/></Rise>}
    </div>
  </Stage>;
}

function Address() {
  return <div style={{fontFamily: mono, color: color.steel, fontSize: 27, fontWeight: 600, display: 'flex', alignItems: 'center', gap: 14}}>
    <span style={{color: color.blue}}>↗</span> d1ovoo.github.io/onebar
  </div>;
}
