(async () => {
  const output = document.querySelector('pre')
  const check = (name, value) => output.textContent += name + (value ? ' OK' : ' FAIL') + '\n'
  const blocked = async fn => {try { await fn(); return false } catch {return true}}
  check('Page isolation',await blocked(()=>parent.document.title))
  check('Storage isolation',await blocked(()=>localStorage.length))
  check('Tab grant',await blocked(()=>ternlet.browser.listTabs()))
  check('No file access',typeof ternlet.files==='undefined')
  check('No RTC',typeof RTCPeerConnection==='undefined')
  check('Offline',await blocked(()=>fetch('https://panel.ternlet.invalid/probe')))
})()
