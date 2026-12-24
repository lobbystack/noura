// Dates in words, in the language chosen in Noura. The engine has no date
// formats of its own. A day is `YYYY-MM-DD`, as `today()` returns it.
import { today } from 'noura:plugin/clock@0.1.1';
import { current } from 'noura:plugin/locale@0.1.1';

const WORDS = {
	en: {
		days: 'Sunday Monday Tuesday Wednesday Thursday Friday Saturday',
		shortDays: 'Sun Mon Tue Wed Thu Fri Sat',
		months:
			'January February March April May June July August September October November December',
		shortMonths: 'Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec',
		near: ['Yesterday', 'Today', 'Tomorrow'],
		date: (day, month, year) => `${month} ${day}${year ? `, ${year}` : ''}`,
		full: (weekday, date) => `${weekday}, ${date}`,
	},
	fr: {
		days: 'dimanche lundi mardi mercredi jeudi vendredi samedi',
		shortDays: 'dim. lun. mar. mer. jeu. ven. sam.',
		months:
			'janvier février mars avril mai juin juillet août septembre octobre novembre décembre',
		shortMonths: 'janv. févr. mars avr. mai juin juill. août sept. oct. nov. déc.',
		near: ['Hier', 'Aujourd’hui', 'Demain'],
		date: (day, month, year) => `${day === 1 ? '1er' : day} ${month}${year ? ` ${year}` : ''}`,
		full: (weekday, date) => `${weekday} ${date}`,
	},
	es: {
		days: 'domingo lunes martes miércoles jueves viernes sábado',
		shortDays: 'dom lun mar mié jue vie sáb',
		months:
			'enero febrero marzo abril mayo junio julio agosto septiembre octubre noviembre diciembre',
		shortMonths: 'ene feb mar abr may jun jul ago sept oct nov dic',
		near: ['Ayer', 'Hoy', 'Mañana'],
		date: (day, month, year) => `${day} de ${month}${year ? ` de ${year}` : ''}`,
		full: (weekday, date) => `${weekday}, ${date}`,
	},
};

const wordsFor = (tag) => WORDS[String(tag ?? current()).slice(0, 2).toLowerCase()] ?? WORDS.en;

function parts(day) {
	const date = new Date(`${String(day).slice(0, 10)}T00:00:00Z`);
	if (Number.isNaN(date.getTime())) throw new Error(`${day} isn't a day such as 2026-01-31.`);
	return date;
}

// `Wednesday, December 23`, with the year when it isn't this one. With
// `{ short: true }`, `Dec 23`.
export function sayDay(day, { short = false } = {}) {
	const date = parts(day);
	const year = date.getUTCFullYear();
	return written(date, {
		weekday: short ? undefined : 'long',
		month: short ? 'short' : 'long',
		day: 'numeric',
		year: String(year) === today().slice(0, 4) ? undefined : 'numeric',
	});
}

// `Yesterday`, `Today`, `Tomorrow`, or what `sayDay` says.
export function sayNear(day, options) {
	const from = Math.round((parts(day) - parts(today())) / 86400000);
	return Math.abs(from) <= 1 ? wordsFor().near[from + 1] : sayDay(day, options);
}

// `Wednesday`, or `Wed` with `{ short: true }`.
export const sayWeekday = (day, { short = false } = {}) =>
	written(parts(day), { weekday: short ? 'short' : 'long' });

// The day `count` days after `day`, or before it when `count` is negative.
export const addDays = (day, count) =>
	new Date(parts(day).getTime() + count * 86400000).toISOString().slice(0, 10);

// `date` in UTC, with the options `toLocaleDateString` takes.
export function written(date, options = {}, tag) {
	const words = wordsFor(tag);
	const { weekday, month, day, year } = options;
	const plain = !weekday && !month && !day && !year;
	const name = (list, index) => words[list].split(' ')[index];
	const long = weekday && name(weekday === 'long' ? 'days' : 'shortDays', date.getUTCDay());
	const said = plain || month === 'long' || month === '2-digit' ? 'months' : 'shortMonths';
	const monthName = (plain || month) && name(said, date.getUTCMonth());
	const inYear = (plain || year) && date.getUTCFullYear();
	const written =
		plain || day
			? monthName
				? words.date(date.getUTCDate(), monthName, inYear)
				: String(date.getUTCDate())
			: [monthName, inYear].filter(Boolean).join(' ');
	return long && written ? words.full(long, written) : long || written;
}
