package app.yourbrain.proof

import android.app.Activity
import android.app.AlertDialog
import android.content.*
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.net.LocalServerSocket
import android.net.LocalSocket
import android.os.*
import android.text.InputType
import android.text.TextUtils
import android.view.*
import android.view.inputmethod.InputMethodManager
import android.widget.*
import androidx.core.content.ContextCompat
import io.noties.markwon.Markwon
import org.json.JSONObject
import java.util.concurrent.Executors
import com.google.zxing.integration.android.IntentIntegrator
import com.google.zxing.BarcodeFormat
import com.journeyapps.barcodescanner.BarcodeEncoder

class MainActivity : Activity() {
    companion object {
        private val local = Executors.newSingleThreadExecutor()
        private val remote = Executors.newSingleThreadExecutor()
        private const val updated = "app.yourbrain.mobile.UPDATED"
    }
    private val prefs by lazy { getSharedPreferences("ui", MODE_PRIVATE) }
    private val markdown by lazy {
        Markwon.builder(this).usePlugin(io.noties.markwon.SoftBreakAddsNewLinePlugin.create()).build()
    }
    private val ink = "#F2F3FF"
    private val lilac = "#BBC1FF"
    private val dim = "#A1ABC6"
    private val mint = "#78E1CB"
    private val surface = "#191E31"
    private val base = "#0C1020"
    private var selected = ""
    private var state = JSONObject()
    private var workspace = JSONObject()
    private var offset = 0
    private var query = ""
    private var fetching = 0
    private var page = "home"
    private var editing: EditText? = null
    private var entry = JSONObject()
    private var writing = false
    private var deviceStatus:TextView? = null
    private var networkBusy = false
    private var usb: LocalServerSocket? = null
    private var usbDialog: AlertDialog? = null
    private lateinit var body: LinearLayout
    private lateinit var toolbar: LinearLayout
    private lateinit var workspaceButton: Button
    private var cursor = 0
    private lateinit var scroll: ScrollView
    private lateinit var message: TextView
    private lateinit var results: LinearLayout
    private lateinit var search: EditText
    private lateinit var badge: TextView
    private val refresh = object : BroadcastReceiver() {
        override fun onReceive(c:Context, i:Intent) { reload() }
    }
    private fun dp(x:Int) = (resources.displayMetrics.density*x).toInt()
    private fun bg(shade:String, radius:Int=16) = GradientDrawable().apply {
        setColor(Color.parseColor(shade)); cornerRadius=dp(radius).toFloat()
    }
    private fun column() = LinearLayout(this).apply { orientation=LinearLayout.VERTICAL }
    private fun row() = LinearLayout(this).apply { gravity=Gravity.CENTER_VERTICAL }
    private fun LinearLayout.pack(v:View,weight:Float=0f,top:Int=0,left:Int=0) {
        addView(v,LinearLayout.LayoutParams(if(weight>0) 0 else if(orientation==LinearLayout.VERTICAL) -1 else -2,-2,weight)
            .apply { setMargins(dp(left),dp(top),0,0) })
    }
    private fun text(value:String, size:Float=15f, shade:String=ink,bold:Boolean=false) = TextView(this).apply {
        text=value; textSize=size; setTextColor(Color.parseColor(shade))
        if(bold) typeface=Typeface.create("sans-serif-medium",Typeface.NORMAL)
        setLineSpacing(dp(2).toFloat(),1f)
    }
    private fun button(label:String,primary:Boolean=false,action:()->Unit) = Button(this).apply {
        text=label; textSize=14f; isAllCaps=false; minWidth=0; minimumWidth=0; minHeight=dp(48)
        background=bg(if(primary) lilac else "#242B45",14)
        setTextColor(Color.parseColor(if(primary) base else ink))
        setPadding(dp(14),dp(10),dp(14),dp(10)); setOnClickListener { action() }
    }
    private fun field(label:String) = EditText(this).apply {
        hint=label; textSize=16f; setTextColor(Color.parseColor(ink)); setHintTextColor(Color.parseColor(dim))
        background=bg(surface); setPadding(dp(14),dp(14),dp(14),dp(14))
        isSaveEnabled=false; importantForAutofill=View.IMPORTANT_FOR_AUTOFILL_NO
    }
    private fun inform(value:String) {
        message.text=value; message.visibility=if(value.isBlank()) View.GONE else View.VISIBLE
    }
    override fun onCreate(savedInstanceState:Bundle?) {
        super.onCreate(savedInstanceState)
        selected=prefs.getString("selected","").orEmpty()
        val frame=column().apply {
            setBackgroundColor(Color.parseColor(base)); isFocusableInTouchMode=true
            setOnApplyWindowInsetsListener { v,ins ->
                v.setPadding(dp(18),ins.systemWindowInsetTop+dp(10),dp(18),ins.systemWindowInsetBottom)
                ins
            }
        }
        body=column().apply { setPadding(0,dp(6),0,dp(30)) }
        scroll=ScrollView(this).apply { addView(body) }
        message=text("Opening local notes…",14f,mint).apply { setPadding(0,dp(8),0,dp(10)) }
        toolbar=column()
        frame.pack(toolbar);frame.pack(message); frame.addView(scroll,LinearLayout.LayoutParams(-1,0,1f))
        setContentView(frame)
        ContextCompat.registerReceiver(this, refresh, IntentFilter(updated), ContextCompat.RECEIVER_NOT_EXPORTED)
        reload()
    }
    override fun onResume() { super.onResume(); if(selected.isNotEmpty()) command("open",selected) }
    override fun onPause() { usbDialog?.dismiss(); keepDraft(); super.onPause() }
    override fun onDestroy() { unregisterReceiver(refresh); super.onDestroy() }
    @Deprecated("Platform back handling")
    override fun onBackPressed() {
        if(writing) return
        when(page){
            "home" -> super.onBackPressed()
            "edit" -> { keepDraft(); home() }
            "preview" -> compose(entry)
            "account" -> devices()
            else -> home()
        }
    }
    private fun screen(name:String){
        fetching++; page=name; editing=null
        deviceStatus=null
        getSystemService(InputMethodManager::class.java).hideSoftInputFromWindow(body.windowToken,0)
        toolbar.removeAllViews();body.removeAllViews(); scroll.scrollTo(0,0); inform("")
    }
    private fun header(title:String, back:()->Unit = { home() }) {
        body.pack(row().apply {
            pack(button("‹ Back"){back()})
            pack(text(title,21f,ink,true),1f,left=14)
        })
    }
    private fun reload(){
        local.execute {
            val result=runCatching { Bridge.call(applicationContext,"status") }
            runOnUiThread {
                if(isDestroyed) return@runOnUiThread
                result.onFailure { inform(it.message.orEmpty()) }.onSuccess { update(it) }
            }
        }
    }
    private fun spaces():List<JSONObject> {
        val all=state.getJSONArray("workspaces")
        return (0 until all.length()).map{all.getJSONObject(it)}
    }
    private fun update(value:JSONObject){
        state=value
        val first=!::badge.isInitialized
        val active=spaces().filter{it.isNull("deletedAt")}
        val next=active.find{it.getString("id")==selected}?:active.first()
        if(!first && next.getString("id")!=selected)keepDraft()
        workspace=next
        if(selected!=workspace.getString("id")){
            selected=workspace.getString("id"); prefs.edit().putString("selected",selected).apply()
            query="";offset=0
            if(!first && page!="workspaces")home()
            command("open",selected)
        }
        if(first) home()
        else if(page=="home"){ workspaceButton.text=workspace.getString("name")+"  ⌄";badge.text=status(); browse() }
        else if(page=="workspaces")workspaces()
        else if(page=="devices")deviceStatus?.text=status()
    }
    private fun status()=when{
        !workspace.optBoolean("linked") || workspace.optBoolean("detached") -> "Local only"
        workspace.optBoolean("paused") -> "Sync paused"
        workspace.optBoolean("running") -> "Syncing…"
        !workspace.isNull("issue") -> workspace.getString("issue")
        workspace.optBoolean("manual") -> "Sync queued"
        workspace.optInt("changes")>0 -> "Saved locally  ·  "+workspace.getInt("changes")+" pending"
        else -> "Saved on device"
    }
    private fun home(){
        screen("home")
        body.pack(row().apply {
            pack(text("Your Brain",26f,ink,true),1f)
            pack(button("Sync"){ devices() })
        })
        workspaceButton=button(workspace.getString("name")+"  ⌄"){workspaces()}.apply {
            background=null;setPadding(0,0,0,0);gravity=Gravity.START or Gravity.CENTER_VERTICAL
            textSize=19f;setTextColor(Color.parseColor(lilac));maxLines=1;ellipsize=TextUtils.TruncateAt.END
        }
        body.pack(workspaceButton,top=10)
        badge=text(status(),13f,mint);body.pack(badge)
        body.pack(button("+   Capture a thought",true){ cursor=0;compose(JSONObject().put("text","").put("id","")) },top=18)
        val draft=prefs.getString("draft:$selected",null)
        if(draft!=null) body.pack(button("Continue saved draft"){compose(JSONObject(draft))},top=10)
        search=field("Search all notes").apply {
            setSingleLine();setText(query);imeOptions=android.view.inputmethod.EditorInfo.IME_ACTION_SEARCH
            setOnEditorActionListener { _,_,_ -> runSearch();true }
        }
        body.pack(row().apply { pack(search,1f); pack(button("Find"){runSearch()},left=8) },top=14)
        results=column(); body.pack(results,top=16); browse()
    }
    private fun runSearch(){
        getSystemService(InputMethodManager::class.java).hideSoftInputFromWindow(search.windowToken,0)
        query=search.text.toString().trim();offset=0;browse()
    }
    private fun browse(){
        val seq=++fetching
        val id=selected
        val opts=JSONObject().put("query",query).put("offset",offset).toString()
        local.execute {
            val response=runCatching { Bridge.call(applicationContext,"browse",id,opts) }
            runOnUiThread {
                if(isDestroyed || seq!=fetching) return@runOnUiThread
                response.onFailure { inform(it.message.orEmpty()) }.onSuccess { render(it) }
            }
        }
    }
    private fun render(data:JSONObject){
        val items=data.getJSONArray("rows")
        results.removeAllViews()
        if(query.isNotEmpty())results.pack(button("Clear search"){search.text.clear();runSearch()})
        if(items.length()==0)results.pack(text(if(query.isEmpty()) "Your notes will appear here." else "No matching notes.",15f,dim),top=18)
        for(i in 0 until items.length()){
            val doc=items.getJSONObject(i)
            val title=doc.getString("thought")
            val sub=doc.getString("summary").trim().removePrefix(title).trim().replace(Regex("\\s+")," ")
            val status=doc.getString("status")
            val tone=when(status){"On hold"->"#F4C483";"Done"->mint;"In progress"->"#8EC9FF";else->lilac}
            results.pack(column().apply {
                background=bg(surface); setPadding(dp(16),dp(14),dp(16),dp(15));isFocusable=true
                val file=doc.getString("title")
                pack(text((if(doc.getBoolean("pinned"))"◆   " else "")+status+(if(file=="Notes.md")"" else "    ·    "+file.removeSuffix(".md")),12f,tone,true))
                pack(text(title,18f,ink,true).apply{maxLines=2;ellipsize=TextUtils.TruncateAt.END},top=6)
                if(sub.isNotBlank())pack(text(sub,14f,dim).apply{maxLines=2;ellipsize=TextUtils.TruncateAt.END},top=5)
                setOnClickListener { command("read",selected,doc.getString("id")) }
            },top=10)
        }
        if(offset>0 || data.getBoolean("more"))results.pack(row().apply {
            if(offset>0)pack(button("Previous"){offset-=40;browse();scroll.scrollTo(0,0)},1f)
            if(data.getBoolean("more"))pack(button("Next"){offset+=40;browse();scroll.scrollTo(0,0)},1f,left=8)
        },top=12)
    }
    private fun nav(label:String,action:()->Unit)=button(label,false,action).apply {
        background=null; setTextColor(Color.parseColor(lilac)); setPadding(dp(8),0,dp(8),0)
    }
    private fun showNote(note:JSONObject,preview:Boolean=false){
        screen(if(preview)"preview" else "read")
        if(preview) editorBar(true)
        else {
            toolbar.pack(row().apply{
                pack(nav("‹  Notes"){home()})
                pack(text(note.getString("title").removeSuffix(".md"),14f,dim).apply{
                    gravity=Gravity.CENTER;maxLines=1;ellipsize=TextUtils.TruncateAt.END
                },1f)
                pack(nav("Edit"){cursor=note.getString("text").length;compose(note)})
            })
            val title=note.getString("thought")
            val first=note.getString("text").lineSequence().firstOrNull()?.trim()?.trimStart('#')?.trim()
            if(first!=title)body.pack(text(title,26f,ink,true),top=16)
        }
        val content=text("",17f).apply { setTextIsSelectable(true);setLineSpacing(dp(5).toFloat(),1f) }
        body.pack(content,top=16)
        val raw=note.getString("text")
        val seq=fetching
        local.execute {
            val rendered=runCatching { markdown.toMarkdown(raw) }
            runOnUiThread {
                if(!isDestroyed && seq==fetching)content.text=if(raw.isBlank())"Nothing to preview yet." else rendered.getOrNull()?:raw
            }
        }
    }
    private fun keepDraft(){
        val control=editing?:return
        cursor=control.selectionStart.coerceAtLeast(0)
        val value=control.text.toString()
        if(value==entry.optString("text"))return
        entry.put("text",value)
        prefs.edit().putString("draft:$selected",entry.toString()).apply()
    }
    private fun saveEntry(copy:Boolean=false){
        if(writing)return
        keepDraft()
        val value=entry.getString("text")
        val capture=copy || entry.getString("id").isEmpty()
        if(capture && value.isBlank()){inform("Write something first.");return}
        writing=true;editing?.isEnabled=false
        command(if(capture)"capture" else "save",selected,if(capture)value else entry.toString())
    }
    private fun editorBar(preview:Boolean){
        val fresh=entry.getString("id").isEmpty()
        toolbar.pack(row().apply {
            pack(nav("‹  Notes"){if(!writing){keepDraft();home()}})
            pack(text(if(fresh)"New thought" else entry.optString("thought","Note"),16f,ink,true).apply{
                gravity=Gravity.CENTER;maxLines=1;ellipsize=TextUtils.TruncateAt.END
            },1f)
            pack(nav("Save"){saveEntry()}.apply{setTextColor(Color.parseColor(mint))})
        })
        toolbar.pack(row().apply {
            background=bg(surface,14);setPadding(dp(4),dp(4),dp(4),dp(4))
            listOf("Write","Preview").forEachIndexed { i,label ->
                val active=preview==(i==1)
                pack(button(label){
                    if(!writing && !active){
                        if(preview)compose(entry) else {keepDraft();showNote(entry,true)}
                    }
                }.apply {
                    isSelected=active
                    isClickable=!active
                    background=if(active)bg("#394163",11) else null
                    setTextColor(Color.parseColor(if(active)ink else dim))
                },1f)
            }
            pack(nav("•••"){if(!writing)draftOptions(fresh)}.apply{contentDescription="Draft options";minimumWidth=dp(48)})
        },top=6)
    }
    private fun draftOptions(fresh:Boolean){
        val choices=if(fresh) arrayOf("Discard draft") else arrayOf("Discard draft","Save as new thought")
        AlertDialog.Builder(this).setTitle("Draft options").setItems(choices){_,i->
            if(i==1)saveEntry(true) else confirm("Discard this draft?","The last saved note will stay unchanged.","Discard"){
                prefs.edit().remove("draft:$selected").apply();home()
            }
        }.show()
    }
    private fun compose(note:JSONObject){
        val old=prefs.getString("draft:$selected",null)
        if(old!=null && page!="preview" && note.toString()!=old){
            AlertDialog.Builder(this).setTitle("A draft is waiting").setMessage("Finish or discard your saved draft first.")
                .setPositiveButton("Open draft"){_,_->compose(JSONObject(old))}.setNegativeButton("Cancel",null).show()
            return
        }
        screen("edit");entry=note
        editorBar(false)
        val raw=field(if(note.getString("id").isEmpty())"Start with a title…" else "Write your note…").apply {
            background=null;setPadding(dp(4),dp(12),dp(4),dp(36))
            textSize=17f;setLineSpacing(dp(5).toFloat(),1f)
            gravity=Gravity.TOP;minLines=14;setText(note.getString("text"));setSelection(cursor.coerceIn(0,text.length))
        }
        editing=raw;body.pack(raw,top=6)
        raw.requestFocus()
        raw.post { if(editing===raw)getSystemService(InputMethodManager::class.java).showSoftInput(raw,InputMethodManager.SHOW_IMPLICIT) }
    }
    private fun confirm(title:String,description:String,button:String,action:()->Unit){
        AlertDialog.Builder(this).setTitle(title).setMessage(description).setNegativeButton("Cancel",null)
            .setPositiveButton(button){_,_->action()}.show()
    }
    private fun section(title:String){
        body.pack(text(title.uppercase(),12f,lilac,true).apply{letterSpacing=.09f},top=24)
    }
    private fun line(label:String,detail:String="",action:()->Unit){
        body.pack(row().apply{
            background=bg(surface,14);isFocusable=true
            setPadding(dp(16),dp(14),dp(14),dp(14))
            pack(column().apply{
                pack(text(label,16f,ink,true))
                if(detail.isNotEmpty())pack(text(detail,13f,dim),top=3)
            },1f)
            pack(text("›",22f,lilac),left=8)
            setOnClickListener{action()}
        },top=8)
    }
    private fun nameDialog(item:JSONObject?=null){
        val name=field("Workspace name").apply{setSingleLine();setText(item?.getString("name").orEmpty());selectAll()}
        val wrap=column().apply{setPadding(dp(22),dp(10),dp(22),0);pack(name)}
        AlertDialog.Builder(this).setTitle(if(item==null)"New workspace" else "Rename workspace")
            .setView(wrap).setNegativeButton("Cancel",null).setPositiveButton("Save"){_,_->
                if(item==null)command("newWorkspace","",name.text.toString())
                else command("rename",item.getString("id"),name.text.toString())
            }.show()
    }
    private fun workspaces(){
        screen("workspaces");header("Workspaces")
        for(item in spaces().filter{it.isNull("deletedAt")}){
            val id=item.getString("id")
            val title=item.getString("name")
            val linked=item.optBoolean("linked")
            body.pack(row().apply{
                background=bg(surface)
                pack(button((if(id==selected)"✓   " else "")+title){select(id)}.apply{
                    background=null;gravity=Gravity.START or Gravity.CENTER_VERTICAL
                    setTextColor(Color.parseColor(if(id==selected)mint else ink))
                },1f)
                pack(nav("•••"){
                    AlertDialog.Builder(this@MainActivity).setTitle(title).setItems(arrayOf("Rename","Delete")){_,i->
                        if(i==0)nameDialog(item) else confirm("Delete $title?",
                            "Move this workspace and its notes to Recently deleted"+(if(linked)" on all linked devices" else "")+"? You can restore it for 30 days.",
                            "Delete workspace"){command("delete",id,title)}
                    }.show()
                }.apply{minimumWidth=dp(48);contentDescription="Manage $title"})
            },top=10)
        }
        body.pack(nav("+   New workspace"){nameDialog()},top=10)
        val deleted=spaces().filter{!it.isNull("deletedAt")}
        if(deleted.isNotEmpty())section("Recently deleted")
        for(item in deleted){
            val title=item.getString("name")
            val days=((item.getLong("deletedAt")+2592000000L-System.currentTimeMillis()+86399999L)/86400000L).coerceAtLeast(0)
            val label=if(item.optString("pending")=="delete")"Waiting to sync" else "$days days left"
            line(title,if(item.isNull("issue"))label else item.getString("issue")){
                confirm("Restore $title?","Return this workspace to your list and any linked devices.","Restore"){command("restore",item.getString("id"))}
            }
        }
        if(!state.isNull("device"))line("Open from cloud","Download or recover a workspace"){command("list")}
    }
    private fun devices(){
        screen("devices")
        header("Sync")
        val item=workspace
        val id=selected
        val device=state.optJSONObject("device")
        body.pack(column().apply{
            background=bg("#1C2440",20);setPadding(dp(20),dp(20),dp(20),dp(20))
            pack(text(item.getString("name"),22f,ink,true))
            pack(text(status(),14f,mint).also{deviceStatus=it},top=5)
            if(item.optBoolean("linked")){
                val paused=item.optBoolean("paused")
                pack(button(if(paused)"Resume sync" else "Sync now",true){command(if(paused)"resume" else "run",id)},top=18)
            }else if(!item.optBoolean("foreign") && device!=null && device.isNull("spaces")){
                pack(button("Publish workspace",true){
                    confirm("Publish this workspace?","Share all its notes with linked devices. To download an existing workspace, choose Open from cloud.","Publish"){command("publish",id)}
                },top=18)
            }
        },top=20)
        if(device==null){
            section("Connect this phone")
            body.pack(button("Create encrypted group",true){
                val name=field("Group name").apply{setText("My group")}
                AlertDialog.Builder(this).setTitle("Create group").setView(name)
                    .setNegativeButton("Cancel",null).setPositiveButton("Create"){_,_->
                        if(name.text.isNotBlank())command("createGroup","",JSONObject().put("name",name.text.toString().trim()).toString())
                    }.show()
            },top=12)
            body.pack(button("Scan invitation QR"){
                if(!networkBusy) IntentIntegrator(this).setDesiredBarcodeFormats(IntentIntegrator.QR_CODE)
                    .setPrompt("Scan a trusted device invitation or your recovery kit")
                    .setBeepEnabled(false).setOrientationLocked(false).initiateScan()
            },top=10)
            body.pack(text("Paste an invitation from a paired device. Your notes stay local until you share them.",15f,dim),top=10)
            val token=field("Token or invitation").apply { inputType=InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD }
            body.pack(token,top=12)
            body.pack(button("Connect",true){
                if(token.text.isNotBlank() && !networkBusy){command("connect","",token.text.toString().trim());token.text.clear()}
            },top=10)
            body.pack(nav("Pair over USB"){if(!networkBusy)usbPair()},top=10)
        }else{
            section("Manage")
            line("Open from cloud","Download or restore a workspace"){command("list")}
            line("Devices",device.getString("label")){account()}
            if(item.optBoolean("foreign"))line("Release old group link","Keep local notes and publish them to this group"){
                confirm("Release the previous link?","Keep this local copy. Old cloud notes and unapplied remote changes remain in the previous group. You can then publish here with fresh encryption keys.","Release link"){command("detachForeign",id)}
            }
            if(item.optBoolean("manual"))body.pack(nav("Cancel queued sync"){command("cancel",id)},top=10)
            if(item.optBoolean("linked") && !item.optBoolean("paused"))body.pack(nav("Pause sync"){command("pause",id)},top=10)
        }
    }
    private fun account(){
        val device=state.optJSONObject("device")?:return devices()
        screen("account");header("Devices"){devices()}
        section("This phone")
        body.pack(text(device.getString("label"),21f,ink,true),top=12)
        if(!state.optBoolean("encrypted") && device.isNull("spaces")) {
            line("Upgrade cloud encryption","Encrypt existing cloud notes; other devices must rejoin"){
                confirm("Upgrade this group?","Update all installations first. Cloud sync will pause until the upgrade finishes. Reinvite other devices afterwards.","Upgrade"){command("upgradeEncryption")}
            }
        }
        if(state.optBoolean("encrypted")) {
            body.pack(text("Cloud notes and names are encrypted. Local notes stay readable without an app lock.",14f,dim),top=12)
            line("Shared OpenRouter key","One key for this group"){command("groupAiStatus")}
            line("Group recovery kit","Reconnect if all other devices are lost"){command("recoveryKit")}
            line("Trusted devices","Revoke another installation"){command("members")}
            line("Revoke a kit or invitation","Disable future joins"){
                val value=field("Paste invitation or recovery kit").apply{inputType=InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD}
                AlertDialog.Builder(this).setTitle("Revoke setup kit").setView(value).setNegativeButton("Cancel",null)
                    .setPositiveButton("Revoke"){_,_->command("revokeInvitation","",value.text.toString().trim());value.text.clear()}.show()
            }
        }
        if(device.isNull("spaces"))line("Invite another device","Single use · 10 minutes"){
            confirm("Invite a trusted device?","It can read, change and delete all shared workspaces and invite other devices.","Create invitation"){command("invite")}
        }
        line("Copy device ID","For removing access"){
            getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Device ID",device.getString("uid")))
            inform("Device ID copied")
        }
        body.pack(nav("Disconnect this phone"){
            confirm("Disconnect this phone?","Local notes stay here. The saved encryption key is removed. Save a recovery kit first if this is your last trusted device. You’ll need another device’s invitation or your recovery kit to reconnect.","Disconnect"){command("disconnect")}
        },top=14)
    }
    // Only listen while the user has the pairing prompt visible. ADB forwards
    // to the random local socket as the Android shell user. The listener has no network port.
    private fun usbPair(){
        if(usb!=null || !state.isNull("device"))return
        val code=java.util.UUID.randomUUID().toString().replace("-","").take(16)
        val name="yourbrain-$code"
        val server=runCatching { LocalServerSocket(name) }.getOrElse { inform("USB pairing unavailable.");return }
        usb=server
        val dialog=AlertDialog.Builder(this).setTitle("Pair over USB")
            .setMessage("Only use a trusted PC. Run the USB pairing tool within 90 seconds. It will read this code automatically.\n\n$code")
            .setNegativeButton("Cancel",null).show()
        usbDialog=dialog
        val timeout=Runnable { dialog.dismiss() }
        body.postDelayed(timeout,90000)
        dialog.setOnDismissListener {
            body.removeCallbacks(timeout)
            usb=null;usbDialog=null
            runCatching { server.close() }
            // Some kernels leave accept blocked after close. Wake the listener.
            Thread { runCatching { LocalSocket().use { it.connect(android.net.LocalSocketAddress(name)) } } }.start()
        }
        Thread {
            val result=runCatching {
                server.accept().use { socket ->
                    check(socket.peerCredentials.uid==2000)
                    socket.soTimeout=5000
                    val stream=java.io.DataInputStream(socket.inputStream)
                    val count=stream.readInt()
                    require(count in 16..8192)
                    val bytes=ByteArray(count)
                    stream.readFully(bytes)
                    val token=String(bytes,Charsets.US_ASCII)
                    require(token.startsWith("yb1.") || token.startsWith("yb2.") || token.startsWith("yb3."))
                    token
                }
            }
            runOnUiThread {
                if(isDestroyed || usb!==server || !dialog.isShowing)return@runOnUiThread
                dialog.dismiss()
                result.onSuccess { command("connect","",it) }.onFailure { inform("USB transfer failed. Try a fresh code.") }
            }
        }.start()
    }
    override fun onActivityResult(requestCode:Int,resultCode:Int,data:Intent?) {
        val scan=IntentIntegrator.parseActivityResult(requestCode,resultCode,data)
        if(scan!=null){
            val value=scan.contents?:return
            if(value.startsWith("yb3."))command("connect","",value) else inform("Scan a Your Brain encrypted invitation.")
            return
        }
        super.onActivityResult(requestCode,resultCode,data)
    }
    private fun sharedAi(hasKey:Boolean){
        val value=field(if(hasKey)"Enter replacement OpenRouter key" else "OpenRouter API key").apply{inputType=InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD}
        val panel=column().apply{
            setPadding(dp(20),dp(10),dp(20),dp(10));pack(text("One key for all trusted group devices and models. Changes are encrypted before upload.",14f,dim));pack(value,top=12)
        }
        val dialog=AlertDialog.Builder(this).setTitle("Shared OpenRouter key").setView(panel)
            .setNegativeButton("Cancel",null).setPositiveButton("Save"){_,_->
                if(value.text.isNotBlank())command("saveGroupAi","",value.text.toString().trim());value.text.clear()
            }
        if(hasKey)dialog.setNeutralButton("Remove for group"){_,_->confirm("Remove shared AI key?","All trusted devices will stop using this key.","Remove"){command("saveGroupAi")}}
        dialog.show()
    }
    private fun trustedDevices(value:JSONObject){
        val members=value.optJSONArray("members")?:return
        val peers=(0 until members.length()).map{members.getJSONObject(it)}.filter{!it.optBoolean("thisDevice")}
        AlertDialog.Builder(this).setTitle("Trusted devices").setItems(peers.map{it.optString("label",it.getString("uid"))}.toTypedArray()){_,i->
            val uid=peers[i].getString("uid")
            confirm("Revoke this device?","It will lose Firebase access. Copied notes and keys cannot be erased. If compromised, create a new group and replace the OpenRouter key.","Revoke"){command("revokeDevice","",uid)}
        }.setNegativeButton("Close",null).show()
    }
    private fun invitation(key:String,recovery:Boolean=false){
        val panel=column().apply{
            setPadding(dp(16),dp(12),dp(16),dp(12))
            pack(text(if(recovery)"Save this in your password manager. It grants group access until revoked, even if every device is lost." else "Scan on the new device within 10 minutes. It grants all group notes and the shared AI key. Clear your clipboard afterwards.",14f,dim))
            val image=ImageView(this@MainActivity).apply{setImageBitmap(BarcodeEncoder().encodeBitmap(key,BarcodeFormat.QR_CODE,768,768));adjustViewBounds=true}
            pack(image,top=10)
        }
        val dialog=AlertDialog.Builder(this).setTitle(if(recovery)"Group recovery kit" else "Invitation ready")
            .setView(panel)
            .setNegativeButton("Close",null).setPositiveButton("Copy invitation"){_,_->
                val clip=ClipData.newPlainText("Your Brain invitation",key)
                clip.description.extras=PersistableBundle().apply {putBoolean("android.content.extra.IS_SENSITIVE",true)}
                getSystemService(ClipboardManager::class.java).setPrimaryClip(clip)
                inform("Invitation copied")
            }.show()
        val close=Runnable { dialog.dismiss() }
        if(!recovery)body.postDelayed(close,600000);dialog.setOnDismissListener{body.removeCallbacks(close)}
    }
    private fun available(value:JSONObject){
        val options=value.getJSONArray("available")
        val here=spaces().map{it.getString("id")}
        val remote=(0 until options.length()).map{options.getJSONObject(it)}.filter{it.getString("id") !in here}
        if(remote.isEmpty()){inform("No more workspaces to download.");return}
        AlertDialog.Builder(this).setTitle("Open from cloud")
            .setItems(remote.map{(if(it.isNull("deletedAt"))"" else "Restore   ·   ")+it.getString("name")}.toTypedArray()){_,i->
                val item=remote[i]
                if(item.isNull("deletedAt"))command("join",item.getString("id"))
                else confirm("Restore workspace?","This will restore the workspace for all linked devices.","Restore"){command("recover",item.getString("id"),item.getLong("rev").toString())}
            }
            .setNegativeButton("Cancel",null).show()
    }
    private fun select(id:String){
        selected=id; prefs.edit().putString("selected",id).apply()
        workspace=spaces().first{it.getString("id")==id};query="";offset=0;home();command("open",id)
    }
    private fun command(action:String,id:String="",input:String=""){
        val network=action in setOf("open","connect","join","list","disconnect","invite","recover","createGroup","upgradeEncryption","members","revokeDevice","recoveryKit","revokeInvitation","groupAiStatus","saveGroupAi")
        val interactive=network && action!="open"
        if(interactive && networkBusy)return
        val origin=page
        if(interactive){networkBusy=true;inform("Connecting…")}
        (if(network) remote else local).execute {
            val result=runCatching { Bridge.call(applicationContext,action,id,input) }
            val save=action=="capture" || action=="save"
            if(save && result.isSuccess)prefs.edit().remove("draft:$id").commit()
            runOnUiThread {
                if(isDestroyed)return@runOnUiThread
                if(interactive) networkBusy=false
                if(save){writing=false;editing?.isEnabled=true}
                result.onSuccess { value ->
                    when(action){
                        "read" -> if(page=="home" && selected==id)showNote(value.put("id",input))
                        "save","capture" -> { query="";offset=0;home();inform("Saved on device");reload() }
                        "open" -> reload()
                        "invite" -> if(page==origin){inform("");invitation(value.getString("invitation"))}
                        "recoveryKit" -> if(page==origin){inform("");invitation(value.getString("invitation"),true)}
                        "members" -> if(page==origin){inform("");trustedDevices(value)}
                        "groupAiStatus" -> if(page==origin){inform("");sharedAi(value.getJSONObject("detail").optBoolean("hasKey"))}
                        "list" -> if(page==origin){inform("");available(value)}
                        "join" -> {update(value);if(page==origin)select(id)}
                        "recover" -> if(page==origin){inform("Restored. Choose the workspace to download it.");available(value)}
                        "newWorkspace" -> {update(value);select(value.getString("created"))}
                        "disconnect" -> {update(value);devices()}
                        else -> {
                            update(value)
                            if(page=="devices")devices()
                            if(page=="workspaces")workspaces()
                            if(page=="account")account()
                            if(action=="connect")inform("Connected. Open from cloud to download your workspace.")
                        }
                    }
                }.onFailure { if(action!="open")inform(it.message?:"Could not finish. Try again.") }
            }
            if(action=="list" && result.isSuccess){ runCatching{Bridge.call(applicationContext,"apply")}; runOnUiThread{if(!isDestroyed)reload()} }
            if(action!="read" && action!="invite")runCatching { Bridge.plan(applicationContext) }.onFailure {
                runOnUiThread { if(!isDestroyed) inform("Sync pending. Reopen to retry.") }
            }
        }
    }
}
