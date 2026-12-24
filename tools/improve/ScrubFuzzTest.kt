package com.kaiharimoto.mastertool.core.files
import kotlin.random.Random
import kotlin.test.Test
class ScrubFuzzTest {
    private val bits = listOf("key","token","secret","password","passcode","authorization","Authorization","Proxy-Authorization","cookie","Set-Cookie","Bearer","basic","--","--api-","-","_","\"","'","\\\"","\\\\\\\"","\\","\\n","\\t",":","=","&","?",";",",","/","//","://","@",".","<",">","<left out>","[","]","{","}","(",")"," ","  ","\t","\n","\n\tat ","\\n\\tat ","JSON input:","For input string: ","input string:","parse literal ","sk-","xai-","gsk_","ghp_","github_pat_","AIza","ya29.","GOCSPX-","eyJ","1//","abc","abcdef","A1b2C3d4","12345","8443","null","true","x","\u0301","\u212A","\u017F","\u0130","é","\uD83C\uDFEE","\u2028","\u0085","\r","\u00A0","code=","state=","sig=","signature=","X-Amz-Signature=","key provided: ","token provided ","\"connection:c1\"","https","host.example","code_verifier=")
    @Test fun write() {
        val r = Random(41)
        val out = java.io.File("/tmp/fuzz.txt").bufferedWriter()
        fun hex(s: String) = s.map { it.code.toString(16).padStart(4, '0') }.joinToString("")
        repeat(150_000) { n ->
            val s = buildString { repeat(r.nextInt(1, 16)) { append(bits[r.nextInt(bits.size)]) } }
            val m = if (n % 500 == 0) s.repeat(200).take(r.nextInt(3_900, 6_000)) else s
            val t = if (m.isNotEmpty() && m.last().isHighSurrogate()) m.dropLast(1) else m
            out.append(hex(t)).append(' ').append(hex(KeyScrub.scrub(t))).append(' ').append(hex(KeyScrub.line(t, 600))).append('\n')
        }
        out.close()
    }
}
