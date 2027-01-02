import {useCurrentFrame} from 'remotion';
import {between, Copy, Emblem, Icon, Label, Panel, Rise, settle, Stage, Title, usePortrait} from '../design';
import {color, metal} from '../theme';

export function Hook() {
  const f = useCurrentFrame();
  const vertical = usePortrait();
  const zoom = settle(f, 27);
  const signalSize = 72 + zoom * 78;
  return <Stage style={{
    display: 'grid', alignItems: 'center', gridTemplateColumns: vertical ? '1fr' : '1fr 760px',
    alignContent: 'center', gap: 86,
  }}>
    <div>
      <Rise delay={5}><Label style={{marginBottom: 28}}>01 &nbsp;/&nbsp; The access problem</Label></Rise>
      <Rise delay={17}><Title size={vertical ? 112 : 109}>Millions of students pay for internet by the <span style={{color: color.blue}}>megabyte.</span></Title></Rise>
      <Rise delay={38}><Copy style={{marginTop: 34}}>A lesson shouldn’t get stuck here.</Copy></Rise>
    </div>
    <Rise delay={1}>
      <Panel style={{padding: vertical ? 52 : 46, borderRadius: 55}}>
        <div style={{height: 139, display: 'flex', alignItems: 'center', justifyContent: 'space-between', padding: '0 16px'}}>
          <Label style={{fontSize: 24, opacity: 1 - zoom * .45}}>9:41</Label>
          <div style={{display: 'flex', alignItems: 'center', gap: 24, transform: `translateX(${-42 * zoom}px)`}}>
            <Emblem size={signalSize} glow={f >= 30}/>
            <svg aria-hidden="true" width="61" height="37" viewBox="0 0 61 37" fill="none" style={{opacity: 1 - zoom * .55}}>
              <rect x="2" y="5" width="50" height="26" rx="6" stroke={color.muted} strokeWidth="3"/>
              <path d="M55 13v10" stroke={color.muted} strokeWidth="4" strokeLinecap="round"/>
              <rect x="8" y="11" width="28" height="14" rx="2" fill={color.muted}/>
            </svg>
          </div>
        </div>
        <div style={{background: '#0f1828', border: '1px solid #485d7c80', padding: 38, borderRadius: 28, marginTop: 30}}>
          <div style={{display: 'flex', justifyContent: 'space-between', alignItems: 'center'}}>
            <Label style={{fontSize: 20}}>Lesson download</Label>
            <Icon name="download" size={34}/>
          </div>
          <div style={{fontSize: vertical ? 136 : 112, fontWeight: 700, lineHeight: 1, letterSpacing: '-.076em', marginTop: 19}}>218 <span style={{fontSize: '.59em'}}>MB</span></div>
          <div style={{height: 9, borderRadius: 8, background: color.edge, margin: '34px 0 25px', overflow: 'hidden'}}>
            <div style={{height: '100%', width: `${between(f, 30, 79, 2, 17)}%`, background: metal, borderRadius: 8}}/>
          </div>
          <div style={{display: 'flex', alignItems: 'center', gap: 15}}>
            <div style={{width: 20, height: 20, borderRadius: '50%', border: `2px solid ${color.edge}`, borderTopColor: color.blue, transform: `rotate(${f * 9}deg)`}}/>
            <Label style={{fontSize: 17, letterSpacing: '.08em'}}>Waiting for a stronger signal</Label>
          </div>
        </div>
        <Label style={{fontSize: 16, marginTop: 29}}>218 MB = six original benchmark lessons</Label>
      </Panel>
    </Rise>
  </Stage>;
}
