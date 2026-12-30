import find from '@salesforce/apex/Search.find';
type Params = { term: string };
find('direct'); // expect: LT004
find<string>('generic'); // expect: LT004
find('cast' as string);
find(<string>'asserted');
find('value'!);
find('value' satisfies string);
find({ term: 'ok' } satisfies Params);
(find as typeof find)('cast');
find!('non-null');
const term = 'wrapped' as const;
find(term);
(document as Document).querySelector('div');
document!.querySelector('div');
document.querySelector!('div');
window.setTimeout(() => {}, 1); // expect: LW005
(window as Window).setTimeout(() => {}, 1);
new (Event as typeof Event)('test');
new Event('test'); // expect: LW019
document.querySelector('match'); // expect: LW009
document.querySelector<HTMLDivElement>('div'); // expect: LW009
(<Document>document).getElementById('x');
(document satisfies Document).getElementById('x');
(window.document as Document).querySelector('x');
(document.querySelector as typeof document.querySelector)('x');
process.env.MODE; // expect: LP028
process!.env.MODE;
(process as NodeJS.Process).env.MODE;
(global as typeof global).process.env.MODE;
global[process!].env.MODE;
(document?.querySelector)('x');
(window?.document).querySelector('x');
document?.querySelector('x'); // expect: LW009
