#include "mascaron_maker.h"

#include <jni.h>
#include <string.h>

extern const uint8_t *mascaron_maker_data;

static void put(uint8_t *to, uint32_t v) { memcpy(to, &v, 4); }

/// The same answer as the Java version of the maker gives. One at a time: Core.java sees to that.
JNIEXPORT jbyteArray JNICALL Java_dev_mascaron_maker_Core_run(JNIEnv *env, jclass c, jbyteArray data, jbyteArray photo, jint width, jint height, jbyteArray options) {
	jbyteArray out = NULL;
	jbyte *d = (*env)->GetByteArrayElements(env, data, NULL), *p = (*env)->GetByteArrayElements(env, photo, NULL), *o = (*env)->GetByteArrayElements(env, options, NULL);
	mascaron_answer *a = NULL;
	if (d && p && o) {
		mascaron_maker_data = (const uint8_t *)d;
		a = mascaron_make(p, (size_t)(*env)->GetArrayLength(env, photo), (uint32_t)width, (uint32_t)height, (const char *)o);
	}
	if (a) {
		const uint32_t text = (uint32_t)strlen(a->text), size = a->ok ? (uint32_t)a->masc_size : 0;
		uint8_t head[12];
		put(head, a->ok ? 1 : 0);
		put(head + 4, size);
		put(head + 8, text);
		out = (*env)->NewByteArray(env, (jsize)(12 + size + text));
		if (out) {
			(*env)->SetByteArrayRegion(env, out, 0, 12, (const jbyte *)head);
			if (size) (*env)->SetByteArrayRegion(env, out, 12, (jsize)size, (const jbyte *)a->masc);
			(*env)->SetByteArrayRegion(env, out, (jsize)(12 + size), (jsize)text, (const jbyte *)a->text);
		}
		mascaron_done(a);
	}
	if (o) (*env)->ReleaseByteArrayElements(env, options, o, JNI_ABORT);
	if (p) (*env)->ReleaseByteArrayElements(env, photo, p, JNI_ABORT);
	if (d) (*env)->ReleaseByteArrayElements(env, data, d, JNI_ABORT);
	return out;
}
