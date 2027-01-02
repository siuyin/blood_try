function updateBooklet() {
  var sel = document.getElementById('what');
  var chk = document.getElementById('booklet');
  if (sel.value === 'one-month') {
    chk.disabled = true;
    chk.checked = false;
  } else {
    chk.disabled = false;
  }
}
document.getElementById('what').addEventListener('change', updateBooklet);
updateBooklet();
