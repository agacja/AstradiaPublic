import test from 'node:test';
import assert from 'node:assert/strict';
import { aspectReflection, dateKey, localNoon, lunarMonth, lunarDay, personalChart, natalReflections, transitReflections, journalReflectionDate, journalSummary, emptyEntry } from '../src/utils/wellbeing.ts';
import { isFreeTab } from '../src/utils/feature-access.ts';
import { setZodiacMode } from '../src/utils/astrology.ts';
const birth = { date:'1994-03-21', time:'10:30', timezoneOffset:1, latitude:52.2, longitude:21, location:'Warsaw', currentLatitude:52.2, currentLongitude:21, currentLocation:'Warsaw' };

test('Wellbeing is paid and existing free personal tools stay free', () => {
  assert.equal(isFreeTab('wellbeing'),false);
  assert.equal(isFreeTab('personal'),true);
});
test('a journal link keeps the reading’s local date across midnight and month boundaries', () => {
  const today = '2024-03-01';
  assert.equal(journalReflectionDate('?reflect=2024-02-29', today), '2024-02-29');
  assert.equal(journalReflectionDate('?reflect=2024-03-01', today), today);
  // Older than yesterday the server no longer reads the day's line.
  for (const search of ['', '?reflect=2023-02-29', '?reflect=2024-02-31', '?reflect=2024-03-02', '?reflect=2024-02-28']) {
    assert.equal(journalReflectionDate(search, today), null);
  }
});
test('lunar calendar handles leap years, wraparound, and exact phase events', () => {
  assert.equal(lunarMonth('2024-02').days.length,29);
  assert.equal(lunarMonth('2025-02').days.length,28);
  for (const month of ['2024-04','2026-12','2027-01']) {
    const cal = lunarMonth(month);
    assert.ok(cal.events.length >= 4);
    assert.ok(cal.events.every(e => e.date.startsWith(month)));
    assert.equal(new Set(cal.events.map(e => e.instant.toISOString())).size,cal.events.length);
  }
  const eclipse = lunarMonth('2024-04').events.find(e => e.phase === 'New Moon')!;
  assert.ok(Math.abs(eclipse.instant.getTime() - Date.parse('2024-04-08T18:21:00Z')) < 10*60_000);
  assert.equal(lunarDay('2024-04-08').phase,'New Moon');
  assert.equal(dateKey(localNoon('2026-12-31')),'2026-12-31');
});
test('personal themes depend on chart, hide houses unless opted in, and recalculate zodiac', () => {
  setZodiacMode('western'); const chart = personalChart(birth)!;
  assert.equal(chart.sun.sign,'Aries');
  assert.ok(natalReflections(chart,false).some(r => r.basis.includes('Aries')));
  assert.ok(!natalReflections(chart,false).some(r => r.id === 'sixth-house'));
  assert.ok(natalReflections(chart,true).some(r => r.id === 'sixth-house'));
  const fractional = personalChart({...birth,time:'15:00',timezoneOffset:5.5})!;
  assert.equal(fractional.sun.longitude,chart.sun.longitude);
  setZodiacMode('vedic'); assert.equal(personalChart(birth)!.sun.sign,'Pisces'); setZodiacMode('western');
  for (const r of transitReflections(chart,'2026-11-26')) assert.ok(Number(r.basis.match(/(\d+\.\d)°/)?.[1]) <= 3);
  assert.deepEqual(transitReflections(null,'2026-11-26'),[]);
});
test('journal summaries ignore missing values, retain zero sleep, and use no planetary scoring', () => {
  const a=emptyEntry('2026-11-25',[]), b=emptyEntry('2026-11-26',[]); a.sleepHours=0; b.sleepHours=8; a.mood=4;
  const summary=journalSummary([a,b].map(entry=>({entry,revision:'test',updatedAt:''})));
  assert.deepEqual(summary.sleep,{value:'4.0',count:2}); assert.deepEqual(summary.mood,{value:'4.0',count:1}); assert.deepEqual(summary.energy,{value:null,count:0});
});

test('capitalized aspect types from the chart engine produce personal reflections', () => {
  const reflection = aspectReflection({planet1:'Transit Saturn',planet2:'Natal Moon',type:'Square',angle:90,orb:1.2,symbol:'□'},'transit');
  assert.ok(reflection);
  assert.match(reflection.text,/tension to explore/);
  assert.match(reflection.basis,/1.2°/);
  assert.ok(transitReflections(personalChart(birth),'2026-11-26').length > 0);
});

// Encoding and presentation contain no sleep interpretation rules.
import { sleepTimestamp, SleepDiaryPreview } from '../src/components/SleepDiaryFields.tsx';
import { emptySleepDiary } from '../src/utils/wellbeing.ts';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
test('sleep diary preserves offsets, unknown versus none, and every saved field', () => {
  assert.equal(sleepTimestamp('2026-11-17T23:30'), '2026-11-17T23:30:00-08:00');
  assert.equal(sleepTimestamp(''), null);
  const d=emptySleepDiary();
  assert.equal(d.caffeine,null);
  Object.assign(d,{bedtime:'2026-11-16T23:00:00+01:00',outOfBed:'2026-11-17T07:00:00+01:00',hoursInBed:8,fallAsleepMinutes:0,awakenings:2,awakeMinutes:20,medicines:'Sample medicine note',morningAlertness:3,daytimeAlertness:3,caffeine:[],alcohol:null,naps:[{at:null,minutes:20}],exercise:[{at:'2026-11-17T18:00:00+01:00',minutes:30}]});
  const html=renderToStaticMarkup(createElement(SleepDiaryPreview,{diary:d}));
  for(const value of ['23:00 UTC+01:00','7','8','0','20','Sleepy','Fairly alert','Sample medicine note','None recorded','Time not recorded','30 min']) assert.ok(html.includes(value),value);
  assert.ok(!html.includes('<strong>Alcohol</strong>'));
});
