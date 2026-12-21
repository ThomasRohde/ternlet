// Read the current Hacker News listing. No requests or page changes.
const stories = []
for (const row of document.querySelectorAll('tr.athing.submission')) {
  const title = row.querySelector('.titleline > a')
  if (!title || !/^\d+$/.test(row.id)) continue
  const info = row.nextElementSibling
  const link = [...(info?.querySelectorAll('a') || [])].find(a => /comment|discuss/.test(a.textContent))
  stories.push({
    id:row.id, rank:parseInt(row.querySelector('.rank')?.textContent) || null,
    title:title.textContent.trim(), url:title.href,
    site:row.querySelector('.sitestr')?.textContent,
    points:parseInt(info?.querySelector('.score')?.textContent) || null,
    user:info?.querySelector('a[href^="user?id="],.hnuser')?.textContent,
    age:info?.querySelector('.age')?.textContent,
    comments:link ? parseInt(link.textContent) || 0 : null
  })
}
return {stories}
