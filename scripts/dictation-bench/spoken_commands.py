"""Commands to be spoken by computer voices, and ordinary sentences that are none (docs/changes/306).

    python spoken_commands.py commands N SEED > commands.txt      one command a line, a short one up to 12 times
    python spoken_commands.py sentences N SEED > sentences.txt    built sentences that ask NEXUS for nothing
    python spoken_commands.py last N SEED > last.txt              the same with other words, for the last round

The names are common first names, the songs are well-known titles; nobody's own data. Which commands NEXUS knows is decided
by its own parser (`heard_commands::measure`), not here.
"""
import random
import re
import sys
from pathlib import Path

APPS = """chrome|google chrome|brave|firefox|edge|spotify|whatsapp|notepad|calculator|paint|word|excel|powerpoint|outlook|onenote|photos|camera|settings|
terminal|file explorer|task manager|snipping tool|clock|calendar|discord|slack|microsoft teams|zoom|vs code|steam|github desktop|cursor|postman|figma|vlc|notion|
telegram|obs studio|audacity|control panel|command prompt|docker desktop|android studio|pycharm|netflix|canva|claude|antigravity|sticky notes|voice recorder""".replace("\n", "").split("|")
PEOPLE = """rahul|priya|ananya|rohit|sneha|vikram|aditya|lakshmi|ravi|suresh|ramesh|kavya|divya|arjun|karthik|deepak|pooja|neha|amit|anjali|swathi|harish|mahesh|srinivas|
venkat|bhavana|sai|teja|naveen|manoj|sandeep|kiran|meera|nandini|ishaan|aarav|vivek|varun|nikhil|akash|shreya|tanvi|gaurav|rakesh|sunita|geetha|padma|imran|ayesha|farhan|
fatima|joseph|mary|gurpreet|harpreet|simran|manpreet|abhishek|siddharth|raghav|mom|dad|mummy|papa|bhaiya|grandma|the family group|the office group""".replace("\n", "").split("|")
SONGS = """kesariya|tum hi ho|naatu naatu|chaiyya chaiyya|kal ho naa ho|believer|shape of you|perfect|blinding lights|samajavaragamana|butta bomma|raataan lambiyan|channa mereya|
apna bana le|why this kolaveri di|jai ho|zinda|kabira|gerua|srivalli|oo antava|arabic kuthu|vaathi coming|counting stars|someone like you|despacito|lover|heeriye|husn|pasoori""".replace("\n", "").split("|")
ARTISTS = "arijit singh|a r rahman|shreya ghoshal|sid sriram|anirudh|taylor swift|ed sheeran|coldplay|pritam|sonu nigam|k s chithra|the weeknd|adele|diljit dosanjh".split("|")
PLACES = "charminar|hitech city|bangalore airport|the railway station|mumbai|pune|gachibowli|connaught place|mysore palace|marine drive|the nearest hospital|whitefield|chennai central|jaipur".split("|")
CITIES = "hyderabad|delhi|mumbai|bangalore|chennai|pune|kolkata|jaipur|kochi|vijayawada|visakhapatnam|london".split("|")
AGENTS = "claude|codex|gemini|cursor|antigravity".split("|")
TASKS = "call mom|drink water|submit the assignment|pay the electricity bill|take my medicine|check the oven|book the tickets|join the meeting|water the plants|send the report".split("|")
MESSAGES = "i will be late|i am on the way|happy birthday|call me when you are free|the meeting is at five|i reached home|please send the notes|good morning|are you coming today|thank you so much".split("|")
TOPICS = "best phones under twenty thousand|python tutorials|cricket score|train timings|how to make biryani|cheap flights to goa|rust async|noise cancelling headphones|laptop stand|gate exam syllabus".split("|")
KEYS = "copy|paste|undo|redo|select all|save|cut|new tab|close tab|reopen the last tab|refresh the page|scroll down|scroll up|zoom in|zoom out|go back|go forward|page down|page up|press enter|press escape".split("|")
FIXED = """volume up|volume down|mute|unmute|mute the sound|increase the volume|decrease the volume|turn up the volume|turn down the volume|make it louder|make it quieter|brightness up|
brightness down|increase the brightness|decrease the brightness|reduce the brightness|dim the screen|pause|pause the music|resume the music|play|stop the music|next song|play the next song|skip this song|
previous song|play the previous song|go back one song|minimize the window|maximize the window|minimize this window|maximize this window|close this window|close the window|switch window|show the desktop|
minimize everything|minimize all windows|snap this window to the left|snap this window to the right|lock the laptop|lock the screen|shut down the laptop|restart the laptop|restart the computer|
put the laptop to sleep|turn off the laptop|shut down the computer|cancel the shutdown|take a screenshot|what time is it|what is the date today|how much battery is left|battery percentage|
is the wifi connected|start dictation|type for me|stop dictation|ghost mode|start ghost mode|exit ghost mode|hand mode|exit hand mode|show my reminders|show my calendar|what is on my calendar today|
read my emails|check my email|any new mails|read my notifications|read my whatsapp messages|show my pull requests|open github dashboard|analyse my screen|what is on my screen|show numbers|
hide the numbers|open the settings|open the downloads folder|open the documents folder|cancel|stop|good morning|how is the weather|is it going to rain today|screen time|what is my screen time today|
undo that|show me the pull requests|clear the notifications|give me my briefing|what did i miss""".replace("\n", "").split("|")

ONES = "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split()
TENS = "_ _ twenty thirty forty fifty sixty seventy eighty ninety".split()


def words(n):
    if n < 20:
        return ONES[n]
    if n < 100:
        return TENS[n // 10] + ("" if n % 10 == 0 else " " + ONES[n % 10])
    return "one hundred" if n == 100 else words(n // 100) + " hundred" + ("" if n % 100 == 0 else " and " + words(n % 100))


SLOTS = {
    "app": APPS, "who": PEOPLE, "song": SONGS, "artist": ARTISTS, "place": PLACES, "city": CITIES, "agent": AGENTS, "task": TASKS, "msg": MESSAGES, "topic": TOPICS, "key": KEYS,
    "pct": [words(n) for n in range(5, 101, 5)] + ["thirty two", "forty eight", "sixty six"], "min": [words(n) for n in (1, 2, 3, 5, 10, 12, 15, 20, 25, 30, 40, 45, 50)],
    "hour": [words(n) for n in range(1, 13)], "pr": [words(n) for n in (3, 7, 12, 18, 24, 42, 56, 117, 230)], "nth": [words(n) for n in range(1, 31)], "day": ["today", "tomorrow"], "ampm": ["am", "pm"],
}
PATTERNS = [(p, w) for w, block in (
    (6, "open {app}|close {app}|switch to {app}|launch {app}|start {app}|open {app} please|can you open {app}|please close {app}|go to {app}"),
    (4, "set the volume to {pct} percent|volume {pct}|set the brightness to {pct} percent|brightness {pct} percent|make the volume {pct}|reduce the brightness to {pct} percent|increase the volume to {pct} percent|"
        "set a timer for {min} minutes|start a timer for {min} minutes|remind me in {min} minutes to {task}|remind me to {task} at {hour} {ampm}|remind me to {task} {day} at {hour} {ampm}|set an alarm for {hour} {ampm}|wake me up at {hour} {ampm}"),
    (4, "play {song}|play {song} on spotify|play songs by {artist}|play {song} by {artist}|play some {artist}|search {topic} on youtube|play {song} on youtube"),
    (4, "open my chat with {who}|send a message to {who} saying {msg}|message {who} saying {msg}|tell {who} on whatsapp that {msg}|open {who}'s chat|send {who} a whatsapp message saying {msg}|read my messages from {who}"),
    (2, "take me to {place}|directions to {place}|how do i get to {place}|what is the weather in {city}|weather in {city}|how is the weather in {city} {day}|search for {topic}|google {topic}|search the web for {topic}"),
    (2, "track {agent}|tell me when {agent} is done|is {agent} done|how is {agent} doing|when {agent} is done shut down the laptop|merge pull request {pr} in nexus|review pull request {pr} in nexus|show pull request {pr} in nexus|ask {agent} to fix the login bug"),
    (3, "{key}|click {nth}|click on settings|click the search box"),
) for p in block.split("|")]
LEADS = ["", "", "", "", "", "", "please ", "can you ", "could you please ", "hey "]


def commands(n, rng):
    here = Path(__file__).resolve().parents[2] / "src-tauri/tests/fixtures/wordings"
    listed = []
    for f in ("wordings.txt", "unseen.txt", "unseen-2.txt", "bulk.txt"):
        wanted = ""
        for line in (here / f).read_text(encoding="utf-8").splitlines():
            if line.startswith("## "):
                wanted = line
            elif line.strip() and line[0] != "#" and "none" not in wanted and "talk" not in wanted:
                listed.append(line.strip())
    seen = {}
    weights = [w for _, w in PATTERNS]
    out = 0
    while out < n:
        turn = rng.random()
        if turn < 0.4:
            s = rng.choice(FIXED if turn < 0.25 else listed)
        else:
            s = re.sub(r"\{(\w+)\}", lambda m: rng.choice(SLOTS[m[1]]), rng.choices(PATTERNS, weights)[0][0])
            lead = rng.choice(LEADS)
            s = s if s.startswith(("can you", "please")) else lead + s
        # a short command has few wordings: it may come again, for another voice
        if seen.get(s, 0) < 12:
            seen[s] = seen.get(s, 0) + 1
            out += 1
            yield s


SUBJECTS = "my brother|my sister|the teacher|our manager|the driver|my friend|the shopkeeper|her cousin|his father|the doctor|a student|the old man|my neighbour|the team|the children".split("|")
VERBS = """was talking about|forgot|remembered|has been looking for|did not like|finally fixed|told everyone about|wrote a long letter about|is worried about|laughed at|was reading about|wanted to buy|lost|
complained about|will never forget""".replace("\n", "").split("|")
THINGS = """the volume of the traffic|the window in the kitchen|the song from the wedding|the new phone|the message from the bank|the light in the hall|the timer on the oven|the meeting last week|the music next door|
the open door|the closed shop|the weather in the hills|the play at school|the screen in the cinema|the calendar on the wall|the mail that never came|the bright side of life|the next train|the previous owner|
the ghost story|the cloud over the lake|the game on sunday|the click of the pen|the pull of the river|the battery of the car|the folder on the table|the lock on the gate|the stop near the temple|the word in the book|the cursor of time""".replace("\n", "").split("|")
ENDS = "|yesterday|this morning|on the way home|after lunch|for no reason|again|last night|in the end|during the holidays|before the exam|at the station|with a smile|all day|on monday".split("|")
STARTS = "|i think |honestly |you know |well |so |they said |yesterday |maybe |of course |by the way |i heard that |it seems ".split("|")
MORE = """i opened the window because it was hot|she closed the shop early {e}|he set the table for {n} people|we played cricket {e}|the volume of water in the tank is {n} litres|we need {n} more chairs {e}|i was reminded of {t}|
{s} plays the flute {e}|{s} opened a new bakery {e}|{s} is searching for a job {e}|the store closes at {n} {e}|{t} made me happy {e}|did you see {t}|what did you think of {t}|why is {t} so important to you|
i have {n} cousins in the village|it takes {n} hours to cook that {e}|nobody noticed {t} {e}|i would rather talk about {t}|{s} said the price went up by {n} percent""".replace("\n", "").split("|")


def sentences(n, rng):
    seen = set()
    while len(seen) < n:
        if rng.random() < 0.55:
            s = f"{rng.choice(STARTS)}{rng.choice(SUBJECTS)} {rng.choice(VERBS)} {rng.choice(THINGS)} {rng.choice(ENDS)}"
        else:
            s = rng.choice(STARTS) + rng.choice(MORE).format(e=rng.choice(ENDS), n=words(rng.randrange(2, 99)), t=rng.choice(THINGS), s=rng.choice(SUBJECTS))
        s = " ".join(s.split())
        if s not in seen:
            seen.add(s)
            yield s


# for the last round only: other people, other things, other forms (nothing was ever repaired with these)
WHO = "my uncle|the plumber|our landlord|the nurse|a tourist|the conductor|my classmate|the carpenter|her aunt|the captain|two strangers|the judge|my grandfather|the farmers|a journalist|the twins".split("|")
DID = """borrowed|painted|argued about|dreamed of|carried|was proud of|could not find|almost dropped|paid for|had never seen|described|kept talking about|gave away|was afraid of|took a picture of|
measured|cleaned|asked nobody about|sold|spent the whole day with""".replace("\n", "").split("|")
WHAT = """the mouse in the attic|the pages of the diary|the switch behind the door|the search for the missing dog|the copy of the contract|the paste made of rice|the note on the fridge|the call of the owl|
the map of the old city|the brightness of the stars|the mute swan|the pause in his speech|the record player|the chrome on the motorcycle|the notepad in her bag|the alarm at the bank|the window seat|
the desktop made of teak|the branch of the mango tree|the request of the villagers|the merge of the two rivers|the screen door|the tab at the restaurant|the timer of the bomb in the film|the hand of the clock|
the messages in the bottle|the settings of the novel|the camera from nineteen eighty|the discord in the family|the slack rope|the word of a friend|the paint on the wall|the reminder of old times|
the close friends of my mother|the play about a king|the next door neighbour|the volume of poems|the sleep of the baby|the lock of hair|the reports of rain""".replace("\n", "").split("|")
WHEN = "|two weeks ago|before sunrise|in the monsoon|at the wedding|while it rained|without a word|every single time|until the lights went out|near the border|for his birthday|since march|in the hospital".split("|")
LEAD = "|apparently |as far as i know |my mother says |back then |it turns out |sadly |to be fair |the paper says |in my dream |no wonder |because ".split("|")
FORMS = """the train to {c} was {n} minutes late {w}|{p} married a doctor from {c} {w}|there were {n} goats on the road {w}|i would never sell {t}|we should have bought {t} {w}|{p} is taller than {q}|
{t} belongs to {q}|it costs {n} rupees to repair {t}|how could {q} forget {t}|nobody in {c} remembers {t}|{q} and {p} are not speaking {w}|i felt sorry for {q} {w}|the tea was cold and {q} left {w}|
{n} people signed the letter {w}|{t} reminds me of {c}|you should have seen {t} {w}|{q} snores louder than {p}|they closed the school in {c} {w}|she opened up about {t} {w}|he turned down the offer {w}""".replace("\n", "").split("|")


def last_sentences(n, rng):
    seen = set()
    while len(seen) < n:
        if rng.random() < 0.5:
            s = f"{rng.choice(LEAD)}{rng.choice(WHO)} {rng.choice(DID)} {rng.choice(WHAT)} {rng.choice(WHEN)}"
        else:
            s = rng.choice(LEAD) + rng.choice(FORMS).format(c=rng.choice(CITIES), n=words(rng.randrange(2, 99)), w=rng.choice(WHEN), t=rng.choice(WHAT), q=rng.choice(WHO), p=rng.choice(PEOPLE[:52]))
        s = " ".join(s.split())
        if s not in seen:
            seen.add(s)
            yield s


if __name__ == "__main__":
    kind, n, seed = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
    for line in {"commands": commands, "sentences": sentences, "last": last_sentences}[kind](n, random.Random(seed)):
        print(line)
