"""The seeded folder laid as 1.3.9 leaves it."""
import sqlite3,json,shutil,os,sys
s,d=sys.argv[1:3]
os.makedirs(d); shutil.copytree(s+"/ai",d+"/ai"); shutil.copytree(s+"/pictures",d+"/pictures")
shutil.copy(s+"/neue-rs-store.db",d+"/kai_master_tool.db")
c=sqlite3.connect(d+"/kai_master_tool.db")
p=json.loads(c.execute("select prefValue from preferenceEntity where prefKey='neue.ui'").fetchone()[0])
p["start"]={"seen":"1.3.9","done":["AI","VOICE","SYNC","WORLD"]}
cloud=sys.argv[3]; os.makedirs(cloud,exist_ok=True)
p["sync"].update(service="folder",folder=cloud,auto=True,deviceName="Desk")
p["ai"].update(active="c",factCheck=False,introSeen=True,uses=9,connections=[{"id":"c","provider":"custom","label":"Paper Lamp","model":"made-up","baseUrl":"http://127.0.0.1:11434/v1"}])
c.execute("update preferenceEntity set prefValue=? where prefKey='neue.ui'",(json.dumps(p),))
ids=[r[0] for r in c.execute("select id from deckEntity order by name desc limit 12")]
c.execute("insert into preferenceEntity(prefKey,prefValue) values('neue.webs',?)",(json.dumps({"webs":[{"id":"w1","name":"Paper Regional","entries":[{"deckId":i,"mine":n==0} for n,i in enumerate(ids)],"updatedAtEpochMs":1798800000000}]}),))
c.commit(); print(c.execute("select count(*) from deckEntity").fetchone())
