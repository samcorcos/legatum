import { test } from './fixtures';
import { openGame } from './autosave';
import { dismissInterstitials } from './turnActions';
import { coreFixture } from '../src/test/coreFixture';
import { researchFixture } from '../src/test/researchFixture';
const KNOWN = ['Irrigation','BronzeWorking','Masonry','Currency','Writing','Mathematics','Engineering','IronWorking','CodeOfLaws','Philosophy','Feudalism'] as never[];
const out = process.env.OUT!;
for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) for (const [name, known] of [['start', []], ['mid', KNOWN]] as const)
  test(`${name} ${size.width}`, async ({ page }) => {
    await page.setViewportSize(size);
    const f = researchFixture('Switzerland');
    f.setup = { ...f.setup, industry: true, rule_experiments: { ...f.setup.rule_experiments, industry: true } } as never;
    f.players[0].techs = [...known]; f.players[0].science = 60; f.players[0].research = null as never; f.players[0].research_queue = [] as never;
    for (const c of f.cities) c.population = 6;
    await openGame(page, coreFixture(f), { turn: 2, waitTurn: false });
    await dismissInterstitials(page);
    await page.locator('.topbar .research-chip').click();
    await page.waitForTimeout(1500);
    const s = (n: string) => page.screenshot({ path: `${out}/${name}-${size.width}-${n}.png` });
    await s('1');
    const places = () => page.evaluate(() => JSON.stringify([document.querySelector('.tree-scroll')!.scrollLeft, ...[...document.querySelectorAll<HTMLElement>('.tree-node')].map((e) => { const r = e.getBoundingClientRect(); return [e.dataset.tech, Math.round(r.x + r.width / 2), Math.round(r.y + r.height / 2)].join(); })]));
    const before = await places();
    await page.locator(`.tree-node[data-tech="${known.length ? 'Gunpowder' : 'Engineering'}"]`).click();
    await page.waitForTimeout(900);
    console.log(name, size.width, 'moved after far click:', before !== await places());
    await s('2');
    await page.getByTestId('tree-details-toggle').click(); await page.mouse.move(5, 300); await page.waitForTimeout(500);
    await s('3');
  });
