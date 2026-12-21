// Request only the selected discussion on Hacker News.
if (!/^\d+$/.test(args.id)) throw Error('Choose a story first.')
const page = Math.min(50, Math.max(1, Number(args.page) || 1))
const response = await fetch('/item?id=' + args.id + '&p=' + page, {credentials:'omit', redirect:'error'})
if (!response.ok) throw Error('Hacker News returned HTTP ' + response.status)
const doc = new DOMParser().parseFromString(await response.text(), 'text/html')
function text(el) {
  if (!el) return ''
  for (const br of el.querySelectorAll('p,br,pre')) br.before('\n\n')
  return el.textContent.trim()
}
const rows = [...doc.querySelectorAll('tr.comtr')]
const comments = []
for (const row of rows.slice(0, Math.min(100,args.max_comments ?? 100))) {
  const body = row.querySelector('.commtext')
  if (body) comments.push({
    user:row.querySelector('a[href^="user?id="],.hnuser')?.textContent,
    age:row.querySelector('.age')?.textContent,
    depth:Number(row.querySelector('.ind')?.getAttribute('indent')) || 0,
    text:text(body).slice(0, Math.min(3000,args.max_chars ?? 3000))
  })
}
return {
  item:{text:text(doc.querySelector('.toptext'))}, comments, commentRowsOnPage:rows.length,
  hasMorePages:!!doc.querySelector('.morelink')
}
