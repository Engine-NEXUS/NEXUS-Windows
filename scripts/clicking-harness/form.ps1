# A window of our own with the usual Windows controls. Writes every use of one to a file: "name TAB what TAB value".
param([string]$log, [int]$x = 40, [int]$y = 40, [string]$title = 'Order form', [int]$slow = 0)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
[System.Windows.Forms.Application]::EnableVisualStyles()
$script:uses = 0
# like a real program, it shows that something happened; -slow makes it need that long for it
function Tell($name, $what, $value) {
  if ($slow -and $what -ne 'focus') { [Threading.Thread]::Sleep($slow) }
  [IO.File]::AppendAllText($log, "$name`t$what`t$value`n")
  if ($what -ne 'focus' -and $said) { $script:uses++; $said.Text = "Done $($script:uses): $name" }
}
$f = New-Object System.Windows.Forms.Form
$f.Text = $title; $f.StartPosition = 'Manual'; $f.Location = "$x,$y"; $f.ClientSize = '860,560'
$said = New-Object System.Windows.Forms.Label; $said.Text = 'Ready'; $said.Location = '520,135'; $said.AutoSize = $true; $f.Controls.Add($said)
$menu = New-Object System.Windows.Forms.MenuStrip
foreach ($m in 'File', 'Edit', 'View', 'Help') {
  $top = New-Object System.Windows.Forms.ToolStripMenuItem $m
  foreach ($i in "$m one", "$m two", "$m three") { $it = New-Object System.Windows.Forms.ToolStripMenuItem $i; $it.add_Click({ Tell $this.Text 'click' '' }); [void]$top.DropDownItems.Add($it) }
  $top.add_DropDownOpened({ Tell $this.Text 'open' '' })
  [void]$menu.Items.Add($top)
}
$f.Controls.Add($menu)
$n = 0
foreach ($b in 'Calculate', 'Preview', 'Print label', 'Refresh list', 'Clear form', 'Search customer', 'Add line', 'Copy address', 'Next page', 'Previous page') {
  $c = New-Object System.Windows.Forms.Button; $c.Text = $b; $c.Size = '130,30'; $c.Location = "$(20 + ($n % 5) * 140),$(40 + [math]::Floor($n / 5) * 38)"; $c.add_Click({ Tell $this.Text 'click' '' }); $f.Controls.Add($c); $n++
}
foreach ($col in @('Red', 'Firebrick'), @('Green', 'SeaGreen'), @('Blue', 'RoyalBlue')) {
  $c = New-Object System.Windows.Forms.Button; $c.Text = "Mark $($n - 9)"; $c.Tag = $col[0]; $c.FlatStyle = 'Flat'; $c.BackColor = $col[1]; $c.ForeColor = 'White'; $c.Size = '130,30'; $c.Location = "$(20 + ($n - 10) * 140),122"; $c.add_Click({ Tell $this.Tag 'click' '' }); $f.Controls.Add($c); $n++
}
$n = 0
foreach ($b in 'First name', 'Last name', 'Street', 'City', 'Phone') {
  $l = New-Object System.Windows.Forms.Label; $l.Text = $b; $l.Location = "20,$(172 + $n * 32)"; $l.AutoSize = $true; $f.Controls.Add($l)
  $c = New-Object System.Windows.Forms.TextBox; $c.Tag = $b; $c.Location = "110,$(168 + $n * 32)"; $c.Width = 200; $c.add_TextChanged({ Tell $this.Tag 'text' $this.Text }); $c.add_Enter({ Tell $this.Tag 'focus' '' }); $f.Controls.Add($c); $n++
}
$n = 0
foreach ($b in 'Gift wrap', 'Express delivery', 'Keep me informed', 'Invoice by post', 'Fragile') {
  $c = New-Object System.Windows.Forms.CheckBox; $c.Text = $b; $c.AutoSize = $true; $c.Location = "340,$(170 + $n * 30)"; $c.add_CheckedChanged({ Tell $this.Text 'check' $this.Checked }); $f.Controls.Add($c); $n++
}
$g = New-Object System.Windows.Forms.GroupBox; $g.Text = 'Size'; $g.Location = '520,166'; $g.Size = '140,130'
$n = 0
foreach ($b in 'Small', 'Medium', 'Large', 'Extra large') { $c = New-Object System.Windows.Forms.RadioButton; $c.Text = $b; $c.Location = "12,$(20 + $n * 26)"; $c.add_CheckedChanged({ if ($this.Checked) { Tell $this.Text 'check' 'True' } }); $g.Controls.Add($c); $n++ }
$f.Controls.Add($g)
$n = 0
foreach ($b in @('Country', 'Austria', 'France', 'India', 'Italy'), @('Payment', 'Card', 'Cash', 'Transfer'), @('Colour', 'Black', 'White', 'Silver')) {
  $l = New-Object System.Windows.Forms.Label; $l.Text = $b[0]; $l.Location = "680,$(170 + $n * 50)"; $l.AutoSize = $true; $f.Controls.Add($l)
  $c = New-Object System.Windows.Forms.ComboBox; $c.DropDownStyle = 'DropDownList'; $c.Tag = $b[0]; $c.AccessibleName = $b[0]; $c.Location = "680,$(188 + $n * 50)"; $c.Width = 150; [void]$c.Items.AddRange($b[1..9]); $c.add_SelectedIndexChanged({ Tell $this.Tag 'choose' $this.Text }); $f.Controls.Add($c); $n++
}
$t = New-Object System.Windows.Forms.TabControl; $t.Location = '20,345'; $t.Size = '400,190'
foreach ($b in 'Overview', 'History', 'Notes') { $p = New-Object System.Windows.Forms.TabPage $b; $t.TabPages.Add($p) }
$t.add_SelectedIndexChanged({ Tell $this.SelectedTab.Text 'tab' '' }); $f.Controls.Add($t)
$b = New-Object System.Windows.Forms.ListBox; $b.Location = '440,345'; $b.Size = '390,190'; $b.AccessibleName = 'Orders'
1..30 | ForEach-Object { [void]$b.Items.Add("Order $(1000 + $_)") }
$b.add_SelectedIndexChanged({ Tell $this.Text 'item' '' }); $f.Controls.Add($b)
$f.add_Shown({ Tell 'window' 'ready' ''; $this.Activate() })
[void]$f.ShowDialog()
