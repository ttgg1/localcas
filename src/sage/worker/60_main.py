def _write_response(response):
    _PROTO_OUT.write(json.dumps(response) + "\n")
    _PROTO_OUT.flush()


def main():
    while True:
        line = sys.stdin.readline()
        if not line:
            break
        line = line.strip()
        if not line:
            continue

        request_id = 0
        try:
            request = json.loads(line)
            if not isinstance(request, dict):
                raise ValueError("request must be a JSON object")
            raw_id = request.get("id")
            if isinstance(raw_id, int) and not isinstance(raw_id, bool):
                request_id = raw_id
            request_type = request.get("type")
            if request_type == "ping":
                _write_response(
                    {
                        "type": "pong",
                        "id": raw_id if isinstance(raw_id, int) else 0,
                        "sage_version": _sage_version,
                    }
                )
            elif request_type == "eval":
                response = _handle_eval(request)
                response["id"] = request_id
                _write_response(response)
            elif request_type == "constants":
                response = _localcas_physical_constants_catalog()
                response["id"] = request_id
                _write_response(response)
            else:
                raise ValueError("unknown request type: %r" % (request_type,))
        except BaseException as exc:
            _write_response(
                {
                    "type": "result",
                    "id": request_id,
                    "ok": False,
                    "latex": None,
                    "text": None,
                    "stdout": "",
                    "stderr": "",
                    "image_path": None,
                    "error": {"kind": type(exc).__name__, "message": str(exc)},
                }
            )


if __name__ == "__main__":
    main()
