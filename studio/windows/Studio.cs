using System;
using System.IO;
using System.Drawing;
using System.Text;
using System.Diagnostics;
using System.Windows.Forms;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using System.Reflection;
using System.Collections.Generic;

[assembly: AssemblyTitle("Dyro Studio")]
[assembly: AssemblyVersion("0.8.0.0")]

sealed class Studio : Form {
    static string compiler;
    const string Starter = "fn main():\n    scores = [14, 19, 22]\n    for score in scores:\n        if score >= 18:\n            print(score)\n";
    static readonly Color Navy = Color.FromArgb(18,24,36), PanelBg = Color.FromArgb(27,36,51);
    static readonly Color Mint = Color.FromArgb(95,231,191);
    readonly RichTextBox source = Editor(false), mirror = Editor(true), console = Editor(true);
    readonly Label left = Heading(), right = Heading(), status = Heading();
    readonly Timer delay = new Timer { Interval = 320 };
    string view = "dyh", file;
    bool dirty, running;
    int revision;
    static Label Heading() {
        return new Label { Height=34, Dock=DockStyle.Top, ForeColor=Mint, BackColor=PanelBg,
            TextAlign=ContentAlignment.MiddleLeft, Padding=new Padding(10,0,0,0) };
    }
    static RichTextBox Editor(bool locked) {
        return new RichTextBox { Font=new Font("Consolas",11), ForeColor=Color.WhiteSmoke,
            BackColor=Navy, BorderStyle=BorderStyle.None, Dock=DockStyle.Fill, DetectUrls=false,
            WordWrap=false, AcceptsTab=true, ReadOnly=locked, HideSelection=false };
    }
    static void Pane(Control host, Label label, RichTextBox editor) {
        host.Padding=new Padding(6);
        host.Controls.Add(editor);
        host.Controls.Add(label);
    }
    public Studio() {
        Font=new Font("Segoe UI",10);
        BackColor=PanelBg;
        MinimumSize=new Size(820,520);
        Size=new Size(1180,760);
        StartPosition=FormStartPosition.CenterScreen;
        KeyPreview=true;
        var bar=new FlowLayoutPanel { Dock=DockStyle.Top, Height=58, Padding=new Padding(8), WrapContents=false };
        bar.Controls.Add(new Label { Text="DYRO   /   Studio", AutoSize=true, ForeColor=Mint,
            Font=new Font("Segoe UI",13,FontStyle.Bold), Margin=new Padding(6,7,20,0) });
        Action<string,Action> button = (title,click) => {
            var b=new Button { Text=title, AutoSize=true, Height=34, FlatStyle=FlatStyle.Flat,
                ForeColor=title=="Run" ? Navy : Color.White, BackColor=title=="Run" ? Mint : Navy };
            b.FlatAppearance.BorderSize=0;
            b.Click+=(s,e)=>click();
            bar.Controls.Add(b);
        };
        button("New",()=>{ if (Discard()) LoadText("", "dyh", null); });
        button("Open",OpenSource);
        button("Save",()=>Save(false));
        button("Save as",()=>Save(true));
        button("Switch",()=>Request("switch"));
        button("Format",()=>Request("format"));
        button("Run",()=>Request("run"));
        var rows=new SplitContainer { Dock=DockStyle.Fill, Orientation=Orientation.Horizontal,
            Size=new Size(1100,680), SplitterDistance=500, SplitterWidth=6 };
        var cols=new SplitContainer { Dock=DockStyle.Fill, Size=new Size(1100,480), SplitterDistance=545, SplitterWidth=6 };
        rows.Panel1.Controls.Add(cols);
        Pane(cols.Panel1,left,source);
        Pane(cols.Panel2,right,mirror);
        Pane(rows.Panel2,status,console);
        Controls.Add(rows);
        Controls.Add(bar);
        delay.Tick+=(s,e)=>Request("project");
        source.TextChanged+=(s,e)=>{ dirty=true; Changed(); };
        FormClosing+=(s,e)=>{ e.Cancel=!Discard(); };
        FormClosed+=(s,e)=>delay.Dispose();
        KeyDown+=(s,e)=>{
            if (!e.Control) return;
            switch(e.KeyCode) {
                case Keys.S: Save(e.Shift); break;
                case Keys.O: OpenSource(); break;
                case Keys.Enter: Request("run"); break;
                case Keys.F: if(!e.Shift)return; Request("format"); break;
                default: return;
            }
            e.SuppressKeyPress=true;
        };
        LoadText(Starter,"dyh",null);
    }
    void Titles() {
        Text=(dirty?"* ":"")+(file==null?"Untitled."+view:Path.GetFileName(file))+"  |  Dyro Studio";
        left.Text="SOURCE     ."+view;
        right.Text="PROJECTION     ."+(view=="dyh"?"dya":"dyh");
    }
    void Changed() {
        revision++;
        Titles();
        delay.Stop();
        delay.Start();
        status.Text="Checking...";
    }
    void LoadText(string text,string language,string path) {
        view=language;
        file=path;
        source.Text=text;
        source.ClearUndo();
        dirty=false;
        Changed();
    }
    bool Discard() {
        if (!dirty) return true;
        var result=MessageBox.Show(this,"Save changes before continuing?","Dyro Studio",MessageBoxButtons.YesNoCancel);
        return result==DialogResult.No || (result==DialogResult.Yes && Save(false));
    }
    void OpenSource() {
        using (var dlg=new OpenFileDialog { Filter="Dyro sources|*.dyh;*.dya", RestoreDirectory=true }) {
            if (dlg.ShowDialog(this)!=DialogResult.OK || !Discard()) return;
            try { LoadText(File.ReadAllText(dlg.FileName), Path.GetExtension(dlg.FileName).Substring(1).ToLowerInvariant(), dlg.FileName); }
            catch (Exception ex) { MessageBox.Show(this,ex.Message); }
        }
    }
    bool Save(bool choose) {
        string path=file;
        if (choose || path==null) {
            using (var dlg=new SaveFileDialog { Filter="Dyro source|*."+view, DefaultExt=view, RestoreDirectory=true }) {
                if (dlg.ShowDialog(this)!=DialogResult.OK) return false;
                path=dlg.FileName;
                if (!Path.GetExtension(path).Equals("."+view,StringComparison.OrdinalIgnoreCase)) {
                    MessageBox.Show(this,"Use ."+view+" or switch views first."); return false;
                }
            }
        }
        try {
            File.WriteAllText(path,source.Text,new UTF8Encoding(false));
            file=path; dirty=false; Titles(); return true;
        } catch (Exception ex) { MessageBox.Show(this,ex.Message); return false; }
    }

    static Dictionary<string,object> Call(string action,string code,string lang,string cwd) {
        var json=new JavaScriptSerializer { MaxJsonLength=16000000 };
        var request=new {jsonrpc="2.0", id=1, method="tools/call",
            @params=new {name="dyro_"+action,arguments=new {view=lang,code=code}}};
        var info=new ProcessStartInfo(compiler,"mcp") { WorkingDirectory=cwd, UseShellExecute=false,
            CreateNoWindow=true,RedirectStandardInput=true,RedirectStandardOutput=true,
            StandardOutputEncoding=new UTF8Encoding(false) };
        using (var proc=Process.Start(info)) {
            var bytes=Encoding.UTF8.GetBytes(json.Serialize(request)+"\n");
            proc.StandardInput.BaseStream.Write(bytes,0,bytes.Length);
            proc.StandardInput.Close();
            var output=proc.StandardOutput.ReadToEndAsync();
            if (!proc.WaitForExit(30000)) { proc.Kill(); throw new TimeoutException("Compiler timed out"); }
            dynamic response=json.DeserializeObject(output.Result);
            return json.Deserialize<Dictionary<string,object>>((string)response["result"]["content"][0]["text"]);
        }
    }
    async void Request(string action) {
        if (action=="run" && running) return;
        delay.Stop();
        if (action=="switch" && dirty && !Discard()) return;
        int token=++revision;
        string input=source.Text, lang=view;
        string cwd=file==null?Environment.CurrentDirectory:Path.GetDirectoryName(file);
        if (action=="run") running=true;
        status.Text=action=="run"?"Compiling and running...":"Checking...";
        try {
            var r=await Task.Run(()=>Call(action=="switch"?"project":action,input,lang,cwd));
            if (IsDisposed || token!=revision) return;
            if (!(bool)r["ok"]) {
                mirror.Clear();
                var log=new StringBuilder();
                if (r.ContainsKey("diagnostics")) {
                    foreach (dynamic d in (object[])r["diagnostics"]) {
                        log.AppendFormat("{0}  {1}:{2}  {3}\n",d["code"],d["line"],d["col"],d["message"]);
                        if (d.ContainsKey("hint") && d["hint"]!=null) log.AppendLine((string)d["hint"]);
                    }
                }
                if (r.ContainsKey("stderr")) log.Append(r["stderr"]);
                console.Text=log.ToString();
                status.Text="Diagnostics";
                return;
            }
            if (action=="switch") {
                LoadText((string)r["projected_code"],(string)r["opposite_view"],null);
                dirty=true; Titles();
            } else if (action=="format") {
                source.Text=(string)r["formatted_code"];
                Changed();
            } else if (action=="run") {
                console.Text=(string)r["stdout"]+(string)r["stderr"];
                status.Text="Completed    /    "+r["compile_ms"]+" ms compile    /    "+r["run_ms"]+" ms run";
                var projection=await Task.Run(()=>Call("project",input,lang,cwd));
                if (!IsDisposed && token==revision) mirror.Text=(string)projection["projected_code"];
            } else {
                mirror.Text=(string)r["projected_code"];
                status.Text="Views synced    /    Ctrl+Enter to run    /    Ctrl+Shift+F to format";
                console.Clear();
            }
        } catch(Exception ex) {
            if (!IsDisposed && token==revision) { status.Text="Compiler error"; console.Text=ex.Message; }
        } finally { if (action=="run") running=false; }
    }
    [STAThread]
    static int Main(string[] args) {
        bool test=args.Length==1 && args[0]=="--self-test";
        string dir=Path.Combine(Path.GetTempPath(),"DyroStudio-"+Guid.NewGuid().ToString("N"));
        try {
            Directory.CreateDirectory(dir);
            compiler=Path.Combine(dir,"dyro.exe");
            using (var src=Assembly.GetExecutingAssembly().GetManifestResourceStream("dyro.exe"))
            using (var dst=File.Create(compiler)) src.CopyTo(dst);
            Application.EnableVisualStyles();
            using (var editor=new Studio()) {
                if (!test) { Application.Run(editor); return 0; }
                var ai=(string)Call("project",editor.source.Text,"dyh",dir)["projected_code"];
                var run=Call("run",ai,"dya",dir);
                if ((string)run["stdout"]!="19\n22\n") return 2;
                if (!(bool)Call("format",ai,"dya",dir)["ok"]) return 3;
                if ((bool)Call("project","fn","dyh",dir)["ok"]) return 4;
                return 0;
            }
        } catch(Exception ex) {
            if (!test) MessageBox.Show(ex.Message,"Dyro Studio");
            return 1;
        } finally {
            try { File.Delete(compiler); Directory.Delete(dir); } catch(IOException) {}
        }
    }
}
